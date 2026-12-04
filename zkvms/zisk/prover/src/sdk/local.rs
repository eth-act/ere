use std::{
    env, fs,
    panic::{self, AssertUnwindSafe},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use ere_compiler_core::Elf;
use ere_prover_core::{CommonError, Input, ProverResource};
use ere_verifier_zisk::{VADCOP_FINAL_HASH_FAMILY, ZiskProgramVk, ZiskProof};
use once_cell::sync::OnceCell;
use parking_lot::{Mutex, MutexGuard};
use proofman_fields::{Field, Goldilocks, PrimeField64};
use proofman_util::DeviceBuffer;
use zisk_common::{HashMode, ProofKind, ZiskPaths, io::ZiskStdin};
use zisk_prover_backend::{
    Asm, AsmOptions, BackendProverOpts, Emu, GuestProgram, ProverClientBuilder, ZiskProver,
};
use zisk_rom_setup::{
    generate_assembly, get_assembly_file_paths_from_id, get_elf_bin_file_path_with_hash,
    get_elf_bin_verkey_file_path_with_hash, get_elf_data_hash, get_output_path,
};
use zisk_sm_rom::CustomRom;

use crate::{
    error::Error,
    sdk::{framed_stdin, panic_msg, proving_key::ensure_proving_key},
};

// Use a shared prover instance to avoid `MpiCtx` get initialized twice, to support multiple
// `ZiskProver` instances creation (e.g. testing different ELFs).
static SHARED_PROVER: OnceCell<Mutex<SharedProver>> = OnceCell::new();

enum SharedProver {
    Asm(ZiskProver<Asm>),
    Emu {
        prover: ZiskProver<Emu>,
        gpu: bool,
        /// The hash of the program that the slot holds.
        loaded: Option<String>,
    },
}

/// The hash of the slot id of this process.
fn slot_hash() -> String {
    format!("ere-{}", std::process::id())
}

/// Returns `program` with the slot id. The emulator prover keeps one ROM for each program id, so a
/// setup with this one id replaces the ROM of the program before it.
fn in_slot(program: &GuestProgram) -> GuestProgram {
    let mut program = program.clone();
    program.program_id.hash_id = slot_hash().into();
    program
}

/// The ROM commit file and the key file of the program `hash` in the ZisK cache.
fn rom_files(hash: &str, gpu: bool) -> [PathBuf; 2] {
    let hash_mode: HashMode = VADCOP_FINAL_HASH_FAMILY.parse().expect("infallable");
    let cache_dir = &ZiskPaths::global().cache;
    [
        get_elf_bin_file_path_with_hash(hash, cache_dir, gpu, hash_mode),
        get_elf_bin_verkey_file_path_with_hash(hash, cache_dir, hash_mode),
    ]
    .map(|file| file.expect("infallable"))
}

#[derive(Clone, Copy)]
struct Config {
    asm_prover: bool,
    setup_on_init: bool,
    unlock_mapped_memory: bool,
    minimal_memory: bool,
    cpu_mops: bool,
    packed: bool,
    max_streams: Option<usize>,
    max_recursive_streams: Option<usize>,
    number_threads_witness: Option<usize>,
    max_witness_stored: Option<usize>,
}

impl Config {
    fn from_env() -> Result<Self, Error> {
        let parse_usize = |key| {
            env::var(key)
                .ok()
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| Error::InvalidEnvVar { key, value })
                })
                .transpose()
        };
        Ok(Self {
            asm_prover: env::var_os("ERE_ZISK_ASM_PROVER").is_some(),
            setup_on_init: env::var_os("ERE_ZISK_SETUP_ON_INIT").is_some(),
            unlock_mapped_memory: env::var_os("ERE_ZISK_UNLOCK_MAPPED_MEMORY").is_some(),
            minimal_memory: env::var("ERE_ZISK_MINIMAL_MEMORY").map_or(Ok(true), |value| {
                value.parse().map_err(|_| Error::InvalidEnvVar {
                    key: "ERE_ZISK_MINIMAL_MEMORY",
                    value,
                })
            })?,
            cpu_mops: env::var_os("ERE_ZISK_CPU_MOPS").is_some(),
            packed: env::var_os("ERE_ZISK_PACKED").is_some(),
            max_streams: parse_usize("ERE_ZISK_MAX_STREAMS")?,
            max_recursive_streams: parse_usize("ERE_ZISK_MAX_RECURSIVE_STREAMS")?,
            number_threads_witness: parse_usize("ERE_ZISK_NUMBER_THREADS_WITNESS")?,
            max_witness_stored: parse_usize("ERE_ZISK_MAX_WITNESS_STORED")?,
        })
    }
}

pub struct LocalProver {
    resource: ProverResource,
    config: Config,
    program: GuestProgram,
    program_vk: ZiskProgramVk,
}

impl LocalProver {
    pub fn new(elf: Elf, resource: &ProverResource) -> Result<Self, Error> {
        let config = Config::from_env()?;

        let program = GuestProgram::from_bytes("guest", elf.0);
        let program_vk = compute_program_vk(resource, &program)?;

        let local = Self {
            resource: resource.clone(),
            config,
            program,
            program_vk,
        };

        if config.setup_on_init {
            local.setup_program(&mut *local.shared_prover()?, &local.program)?;
        }

        Ok(local)
    }

    /// Builds the four ASM binaries of the setup of the ASM prover into the ZisK cache, unless it
    /// holds all four.
    pub fn preprocess(&self) -> Result<(), Error> {
        // The setup of the shared prover writes the same files, so it must not run meanwhile.
        let _shared_prover = SHARED_PROVER.get().map(Mutex::lock);
        let cache_dir = get_output_path(&None).map_err(Error::Setup)?;
        build_setup_binaries(self.program.elf(), &cache_dir)
    }

    /// Replaces the program.
    pub fn setup(&mut self, elf: Elf) -> Result<(), Error> {
        let program = GuestProgram::from_bytes("guest", elf.0);
        if program.program_id == self.program.program_id {
            return Ok(());
        }

        let program_vk = compute_program_vk(&self.resource, &program)?;

        if self.config.setup_on_init {
            self.setup_program(&mut *self.shared_prover()?, &program)?;
        }

        self.program = program;
        self.program_vk = program_vk;
        Ok(())
    }

    pub fn program_vk(&self) -> ZiskProgramVk {
        self.program_vk
    }

    pub fn prove(&self, input: &Input) -> Result<(ZiskProof, Duration), Error> {
        let mut shared_prover = self.shared_prover()?;
        self.setup_program(&mut shared_prover, &self.program)?;

        let stdin = ZiskStdin::from_vec(framed_stdin(input.stdin()));

        let started = Instant::now();
        let output = match &*shared_prover {
            SharedProver::Asm(prover) => prover
                .prove(&self.program, stdin)
                .wrap_proof(ProofKind::VadcopFinalMinimal)
                .run(),
            SharedProver::Emu { prover, .. } => prover
                .prove(&in_slot(&self.program), stdin)
                .wrap_proof(ProofKind::VadcopFinalMinimal)
                .run(),
        }
        .map_err(Error::Prove)?;
        let proving_time = started.elapsed();

        let proof = output
            .get_proof()
            .get_vadcop_final_proof()
            .map_err(|err| Error::Prove(err.into()))?;

        Ok((ZiskProof(proof), proving_time))
    }

    /// Sets up `program` in `prover`, unless the slot of the emulator prover holds it.
    fn setup_program(
        &self,
        prover: &mut SharedProver,
        program: &GuestProgram,
    ) -> Result<(), Error> {
        match prover {
            SharedProver::Asm(prover) => {
                prover.setup(program).run().map_err(Error::Setup)?;
            }
            SharedProver::Emu {
                prover,
                gpu,
                loaded,
            } if loaded.as_deref() != Some(program.hash()) => {
                *loaded = None;
                prover
                    .setup(&in_slot(program))
                    .run()
                    .map_err(Error::Setup)?;
                // The prover looks for the ROM files at the names of the slot. Its loader takes
                // the size of a symbolic link for the size of the file, so the links are hard.
                for (file, link) in rom_files(program.hash(), *gpu)
                    .into_iter()
                    .zip(rom_files(&slot_hash(), *gpu))
                {
                    let _ = fs::remove_file(&link);
                    fs::hard_link(&file, &link)
                        .map_err(|err| CommonError::write_file("cache", &link, err))?;
                }
                *loaded = Some(program.hash().to_string());
            }
            SharedProver::Emu { .. } => {}
        }
        Ok(())
    }

    fn shared_prover(&self) -> Result<MutexGuard<'static, SharedProver>, Error> {
        SHARED_PROVER
            .get_or_try_init(|| Ok(Mutex::new(build_prover(&self.config, &self.resource)?)))
            .map(Mutex::lock)
    }
}

impl Drop for LocalProver {
    /// Removes the links of the slot from the ZisK cache.
    fn drop(&mut self) {
        let mut shared_prover = SHARED_PROVER.get().map(Mutex::lock);
        if let Some(SharedProver::Emu { gpu, loaded, .. }) = shared_prover.as_deref_mut() {
            *loaded = None;
            for link in rom_files(&slot_hash(), *gpu) {
                let _ = fs::remove_file(link);
            }
        }
    }
}

/// Builds the four ASM binaries of the setup of `elf` into `cache_dir`, unless it holds all four.
pub(crate) fn build_setup_binaries(elf: &[u8], cache_dir: &Path) -> Result<(), Error> {
    let binaries = get_assembly_file_paths_from_id(&get_elf_data_hash(elf), cache_dir, false);
    if !binaries.iter().all(|binary| binary.exists()) {
        // The generator panics on an operation it does not support, such as `Profile`.
        panic::catch_unwind(AssertUnwindSafe(|| {
            generate_assembly(elf, cache_dir, false, false)
        }))
        .map_err(|err| Error::Setup(anyhow::anyhow!(panic_msg(err))))?
        .map_err(Error::Setup)?;
    }
    Ok(())
}

fn build_prover(config: &Config, resource: &ProverResource) -> Result<SharedProver, Error> {
    ensure_proving_key().map_err(Error::ProvingKey)?;

    let mut opts = BackendProverOpts::default();
    if cfg!(feature = "cuda") && resource.is_gpu() {
        opts = opts.gpu();
    }
    if config.cpu_mops {
        opts = opts.cpu_mops();
    }
    if config.minimal_memory {
        opts = opts.minimal_memory();
    }
    if config.packed {
        opts = opts.packed();
    }
    if let Some(max_streams) = config.max_streams {
        opts = opts.max_streams(max_streams);
    }
    if let Some(max_recursive_streams) = config.max_recursive_streams {
        opts = opts.max_recursive_streams(max_recursive_streams);
    }
    if let Some(number_threads_witness) = config.number_threads_witness {
        opts = opts.number_threads_witness(number_threads_witness);
    }
    if let Some(max_witness_stored) = config.max_witness_stored {
        opts = opts.max_witness_stored(max_witness_stored);
    }

    let mut asm_options = AsmOptions::default();
    if config.unlock_mapped_memory {
        asm_options = asm_options.unlock_mapped_memory();
    }
    opts = opts.with_asm_options(asm_options);

    let builder = ProverClientBuilder::new().with_prover_options(opts);
    if config.asm_prover {
        builder.asm().build().map(SharedProver::Asm)
    } else {
        builder.emu().build().map(|prover| SharedProver::Emu {
            prover,
            gpu: cfg!(feature = "cuda") && resource.is_gpu(),
            loaded: None,
        })
    }
    .map_err(Error::BuildProver)
}

/// Vendored from [`zisk_rom_setup::rom_merkle_setup`] to do program setup without creating
/// `ProofCtx` or generating assembly, which can only be created once due to mpi initialization.
/// Shares the cache files of `rom_merkle_setup` with the prover setup.
pub(crate) fn compute_program_vk(
    resource: &ProverResource,
    program: &GuestProgram,
) -> Result<ZiskProgramVk, Error> {
    type F = Goldilocks;

    struct Guard(bool);

    impl Drop for Guard {
        fn drop(&mut self) {
            proofman_starks_lib_c::set_gpu_mode_c(self.0);
        }
    }

    let hash_mode: HashMode = VADCOP_FINAL_HASH_FAMILY.parse().expect("infallable");
    let mut custom_rom_trace = CustomRom::build::<F>(program.elf())?;

    let buffer = custom_rom_trace.get_buffer::<F>();
    let arity = hash_mode.merkle_tree_arity();
    let n = custom_rom_trace.num_rows() as u64;
    let n_extended = hash_mode.blowup_factor() * n;
    let n_bits = n.trailing_zeros() as u64;
    let n_bits_ext = n_extended.trailing_zeros() as u64;
    let n_cols = custom_rom_trace.num_cols() as u64;
    let mut root = [F::ZERO; 4];

    let gpu = cfg!(feature = "cuda") && resource.is_gpu();
    let cache_dir = &ZiskPaths::global().cache;
    fs::create_dir_all(cache_dir)
        .map_err(|err| CommonError::create_dir("cache", cache_dir, err))?;
    let elf_bin_path = get_elf_bin_file_path_with_hash(program.hash(), cache_dir, gpu, hash_mode)
        .expect("infallable");

    proofman_starks_lib_c::set_hash_family_c(VADCOP_FINAL_HASH_FAMILY);

    let _guard = Guard(gpu);
    proofman_starks_lib_c::set_gpu_mode_c(false);

    proofman_starks_lib_c::write_custom_commit_c(
        root.as_mut_ptr() as *mut u8,
        arity,
        n_bits,
        n_bits_ext,
        n_cols,
        DeviceBuffer::default().get_ptr(),
        buffer.as_ptr() as *mut u8,
        &elf_bin_path.to_string_lossy(),
    );

    let vk = root.map(|field| field.as_canonical_u64());
    let elf_verkey_bin_path =
        get_elf_bin_verkey_file_path_with_hash(program.hash(), cache_dir, hash_mode)
            .expect("infallable");
    fs::write(&elf_verkey_bin_path, vk.map(u64::to_le_bytes).concat())
        .map_err(|err| CommonError::write_file("cache", &elf_verkey_bin_path, err))?;

    Ok(ZiskProgramVk(vk))
}
