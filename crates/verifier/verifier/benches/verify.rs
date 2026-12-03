use core::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use ere_catalog::zkVMKind;
use ere_verifier::Verifier;

macro_rules! bench_verifier {
    ($zkvm_kind:ident) => {
        paste::paste! {
            fn [<bench_ $zkvm_kind:lower>](c: &mut Criterion) {
                const PROGRAM_VK: &[u8] = include_bytes!(concat!("../../../../zkvms/", stringify!([<$zkvm_kind:lower>]), "/verifier/tests/fixtures/program_vk.bin"));
                const PROOF: &[u8] = include_bytes!(concat!("../../../../zkvms/", stringify!([<$zkvm_kind:lower>]), "/verifier/tests/fixtures/proof.bin"));

                let verifier = Verifier::new(zkVMKind::$zkvm_kind, PROGRAM_VK).unwrap();

                let id = concat!("verify/", stringify!([<$zkvm_kind:lower>]));
                c.bench_function(id, |b| {
                    b.iter(|| verifier.verify(black_box(PROOF)).unwrap());
                });
            }
        }
    };
}

bench_verifier!(OpenVM);
bench_verifier!(SP1);
bench_verifier!(Zisk);
bench_verifier!(LambdaVM);
bench_verifier!(Pico);

criterion_group!(
    verify,
    bench_openvm,
    bench_sp1,
    bench_zisk,
    bench_lambdavm,
    bench_pico,
);
criterion_main!(verify);
