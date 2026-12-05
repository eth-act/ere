# Changelog

## [0.21.0](https://github.com/eth-act/ere/compare/v0.20.4...v0.21.0) (2026-12-05)


### Features

* add verify_any_exit_code and update sp1 to v6.10.0 ([#490](https://github.com/eth-act/ere/issues/490)) ([27f9513](https://github.com/eth-act/ere/commit/27f9513141a3902c26273f0d39795444ba67bfd0))
* openvm smaller program vk ([#487](https://github.com/eth-act/ere/issues/487)) ([66e0d1e](https://github.com/eth-act/ere/commit/66e0d1e923f56ef72bea3508490b610bf8fbb63b))
* pico smaller program vk ([#489](https://github.com/eth-act/ere/issues/489)) ([f106993](https://github.com/eth-act/ere/commit/f106993f853b26dcd17516ad31372bad7b05ef89))
* split into multiple workspaces and remove openvm and zisk forks ([#493](https://github.com/eth-act/ere/issues/493)) ([eccbab7](https://github.com/eth-act/ere/commit/eccbab7c481b531ad5e377dd3c0f10bc1aeb7b6d))


### Bug Fixes

* bump dependencies with security alerts ([#494](https://github.com/eth-act/ere/issues/494)) ([1f19d0c](https://github.com/eth-act/ere/commit/1f19d0c6a5eb00a99b7a4ad15fe2df67e588eced))
* **openvm:** wrap proof to min size ([#491](https://github.com/eth-act/ere/issues/491)) ([e66ccb7](https://github.com/eth-act/ere/commit/e66ccb797440217384904fe59f9a52e4b95f0e72))
* remove pat in CI ([#492](https://github.com/eth-act/ere/issues/492)) ([9b3e0cb](https://github.com/eth-act/ere/commit/9b3e0cbf959850b2df889f54b52a6b37263ae17a))

## [0.20.4](https://github.com/eth-act/ere/compare/v0.20.3...v0.20.4) (2026-11-24)


### Bug Fixes

* make `preprocess` build everything the prover builds for a program on the CPU ([#484](https://github.com/eth-act/ere/issues/484)) ([038c946](https://github.com/eth-act/ere/commit/038c94643ba8538c3d0550b37855363cb2582bae))

## [0.20.3](https://github.com/eth-act/ere/compare/v0.20.2...v0.20.3) (2026-11-23)


### Features

* add `zkVMProver::preprocess` to build the disk caches of a program ([#482](https://github.com/eth-act/ere/issues/482)) ([c5030e7](https://github.com/eth-act/ere/commit/c5030e71434508195baca6231f4112a8a5dc2fa2))

## [0.20.2](https://github.com/eth-act/ere/compare/v0.20.1...v0.20.2) (2026-11-18)


### Features

* cleanup and hardening ([#480](https://github.com/eth-act/ere/issues/480)) ([af34e35](https://github.com/eth-act/ere/commit/af34e35a68492744c3d7af7d260164d3788a12c4))
* **openvm:** build `rust-customized` guests with `openvm-1.97.1` ([#478](https://github.com/eth-act/ere/issues/478)) ([503ad51](https://github.com/eth-act/ere/commit/503ad51a861d88ccbb3aa840cb42320f577c36ab))
* update pico to v3.1.5, proving the test monitor suites within a 128 GB memory limit ([#477](https://github.com/eth-act/ere/issues/477)) ([764d067](https://github.com/eth-act/ere/commit/764d0675979a4fc72927d0de4239074772cf3553))

## [0.20.1](https://github.com/eth-act/ere/compare/v0.20.0...v0.20.1) (2026-11-17)


### Features

* **dockerized:** limit container memory by env variable with sane default value ([#476](https://github.com/eth-act/ere/issues/476)) ([6e2ce18](https://github.com/eth-act/ere/commit/6e2ce183d54fd3d2bcf8d51fc42a6dc228d8cc78))
* update pico for the zkEVM standards ([#472](https://github.com/eth-act/ere/issues/472)) ([1008eed](https://github.com/eth-act/ere/commit/1008eedaae2c6e74c171c87967c3aa9ca983ef09))
* update pico to v3.1.3 ([#474](https://github.com/eth-act/ere/issues/474)) ([de784c6](https://github.com/eth-act/ere/commit/de784c6d1a0bb82b8cfd9e48b13d4dbabd8957df))
* update pico to v3.1.4 ([#475](https://github.com/eth-act/ere/issues/475)) ([c0a4126](https://github.com/eth-act/ere/commit/c0a4126fe62c444be0b87398c48d8cb7ae530c88))

## [0.20.0](https://github.com/eth-act/ere/compare/v0.19.6...v0.20.0) (2026-10-31)


### Features

* add compliance wrapper note ([#466](https://github.com/eth-act/ere/issues/466)) ([f072943](https://github.com/eth-act/ere/commit/f0729436fc38a38717cfcd720b06d3f09ab09f54))
* add pico ([#465](https://github.com/eth-act/ere/issues/465)) ([0e8c4e0](https://github.com/eth-act/ere/commit/0e8c4e0c7fe8897fb3024af0cb8afc803c101f58))
* update zisk to v1.4.0-alpha ([#470](https://github.com/eth-act/ere/issues/470)) ([57ec0d7](https://github.com/eth-act/ere/commit/57ec0d7a66da4e9b9fecb4dfd009516bc06f7804))

## [0.19.6](https://github.com/eth-act/ere/compare/v0.19.5...v0.19.6) (2026-10-27)


### Bug Fixes

* drop unused imports so Rust programs can link libere_verifier_c ([#463](https://github.com/eth-act/ere/issues/463)) ([9b63779](https://github.com/eth-act/ere/commit/9b637792b8f697b1f1c1809ad2ac38fe55a98706))

## [0.19.5](https://github.com/eth-act/ere/compare/v0.19.4...v0.19.5) (2026-10-22)


### Features

* update sp1 to v6.9.0 ([#458](https://github.com/eth-act/ere/issues/458)) ([020886c](https://github.com/eth-act/ere/commit/020886c1492727358619154db213792738e05fd6))


### Miscellaneous Chores

* release 0.19.5 [skip ci] ([#459](https://github.com/eth-act/ere/issues/459)) ([632ac47](https://github.com/eth-act/ere/commit/632ac479f1395965791ac2d1c01cc82d83e49701))

## [0.19.4](https://github.com/eth-act/ere/compare/v0.19.3...v0.19.4) (2026-10-21)


### Features

* use upstream openvm-accelerators for the OpenVM zkvm_* interface ([#453](https://github.com/eth-act/ere/issues/453)) ([1abce93](https://github.com/eth-act/ere/commit/1abce938e95f0959139697582be6b287f8723eec))


### Bug Fixes

* remove server container when startup fails ([#455](https://github.com/eth-act/ere/issues/455)) ([e1467cc](https://github.com/eth-act/ere/commit/e1467cc7d7727ff39493df8f1c62fe12ec2f5000))

## [0.19.3](https://github.com/eth-act/ere/compare/v0.19.2...v0.19.3) (2026-10-21)


### Features

* update zisk to v1.3.2-alpha ([#451](https://github.com/eth-act/ere/issues/451)) ([7bceb92](https://github.com/eth-act/ere/commit/7bceb92f69a94fcd540e85fdf46643a5ae433831))

## [0.19.2](https://github.com/eth-act/ere/compare/v0.19.1...v0.19.2) (2026-10-10)


### Bug Fixes

* drop dead code when merging the ELF verifier archive ([#448](https://github.com/eth-act/ere/issues/448)) ([c65b531](https://github.com/eth-act/ere/commit/c65b53172f9a9eeb3b81d05b5ef29f0432570c7f))

## [0.19.1](https://github.com/eth-act/ere/compare/v0.19.0...v0.19.1) (2026-10-06)


### Features

* add zkVMProver::profile with pprof output format ([#444](https://github.com/eth-act/ere/issues/444)) ([4e3af75](https://github.com/eth-act/ere/commit/4e3af75366af485013f485ddf659c1161415c32a))


### Bug Fixes

* sp1 verifier check exit code ([#446](https://github.com/eth-act/ere/issues/446)) ([f0b439f](https://github.com/eth-act/ere/commit/f0b439f077d2aecee58866b9008e79d1cba22aba))

## [0.19.0](https://github.com/eth-act/ere/compare/v0.18.1...v0.19.0) (2026-10-02)


### Features

* add lambdavm ([#435](https://github.com/eth-act/ere/issues/435)) ([bcdb1b4](https://github.com/eth-act/ere/commit/bcdb1b463ec5133dcb25879e95c0a65d710c53ec))
* allow switch to different ELF ([#436](https://github.com/eth-act/ere/issues/436)) ([77e2aae](https://github.com/eth-act/ere/commit/77e2aae2b92bc0231a3603749ee1a30f8e89c87d))
* avoid having zisk pk in image and download on demand ([#428](https://github.com/eth-act/ere/issues/428)) ([225ce84](https://github.com/eth-act/ere/commit/225ce841dbdc33f28e509c5516c907cb8e7a039f))
* update zisk to v1.3.0-alpha and use blake3 hash family ([#430](https://github.com/eth-act/ere/issues/430)) ([e49696e](https://github.com/eth-act/ere/commit/e49696e5e1bfedbfd6a8f4009140b72005ce72e3))
* update zisk to v1.3.1-alpha ([#445](https://github.com/eth-act/ere/issues/445)) ([96fabc2](https://github.com/eth-act/ere/commit/96fabc2a5c52a4ecd7f9f50a1dd2173454fea1eb))
* use AOT compiled executor in zisk ([#441](https://github.com/eth-act/ere/issues/441)) ([f68dedf](https://github.com/eth-act/ere/commit/f68dedf4d71119e1aba37782872281d39aefd086))


### Bug Fixes

* localize symbols of ere-verifier ([#431](https://github.com/eth-act/ere/issues/431)) ([9c9ca2b](https://github.com/eth-act/ere/commit/9c9ca2bc53d76de388fbead88850e42c9ffda4ca))

## [0.18.1](https://github.com/eth-act/ere/compare/v0.18.0...v0.18.1) (2026-09-15)


### Bug Fixes

* bound the allocation a bincode decode may be asked for ([#423](https://github.com/eth-act/ere/issues/423)) ([a0cd8d6](https://github.com/eth-act/ere/commit/a0cd8d6bde5e17779ee4d665880e32f49e386099))

## [0.18.0](https://github.com/eth-act/ere/compare/v0.17.0...v0.18.0) (2026-09-03)


### Features

* update sp1 to v6.6.0 ([#421](https://github.com/eth-act/ere/issues/421)) ([5a7cce6](https://github.com/eth-act/ere/commit/5a7cce65d4257d815b6ebfa372168ad0bf0b7303))
* update zisk to v1.2.0-alpha ([#418](https://github.com/eth-act/ere/issues/418)) ([4968be3](https://github.com/eth-act/ere/commit/4968be37328767597ea92fa943e27f739c30c555))

## [0.17.0](https://github.com/eth-act/ere/compare/v0.16.3...v0.17.0) (2026-08-29)


### Features

* add zkVMProver::execute_estimated_cost with impls for all 3 zkVMs ([#416](https://github.com/eth-act/ere/issues/416)) ([9eff5dd](https://github.com/eth-act/ere/commit/9eff5dd1db4d33ae60d71e5e2d10ae8d7c191ff1))

## [0.16.3](https://github.com/eth-act/ere/compare/v0.16.2...v0.16.3) (2026-08-25)


### Bug Fixes

* openvm zkvm accelerator ([#413](https://github.com/eth-act/ere/issues/413)) ([a956a62](https://github.com/eth-act/ere/commit/a956a6239b9ee455345445aad8900334db43b2dc))

## [0.16.2](https://github.com/eth-act/ere/compare/v0.16.1...v0.16.2) (2026-08-21)


### Bug Fixes

* disable avx512 for zisk prover ([#410](https://github.com/eth-act/ere/issues/410)) ([2d1529a](https://github.com/eth-act/ere/commit/2d1529a965bae28ead531333bfae8c45300a3a13))
* use arg for MAKEFLAGS for overriding ([#412](https://github.com/eth-act/ere/issues/412)) ([3f854dd](https://github.com/eth-act/ere/commit/3f854dd728fa9f9af7b299293338b3f79e104492))

## [0.16.1](https://github.com/eth-act/ere/compare/v0.16.0...v0.16.1) (2026-08-20)


### Bug Fixes

* update vk to new zisk pk/vk ([#408](https://github.com/eth-act/ere/issues/408)) ([bf4ebfb](https://github.com/eth-act/ere/commit/bf4ebfbf5c793d715369783121dc20f4c990213a))

## [0.16.0](https://github.com/eth-act/ere/compare/v0.15.0...v0.16.0) (2026-08-19)


### Features

* add cancel timeout on the prove helper func ([#407](https://github.com/eth-act/ere/issues/407)) ([8295d94](https://github.com/eth-act/ere/commit/8295d94b4598ef14e6c35fff3dd4935f60f2f7ff))
* udpate sp1 to v6.4.0 ([#406](https://github.com/eth-act/ere/issues/406)) ([0e27a37](https://github.com/eth-act/ere/commit/0e27a3759d1c31301890a5645b256cfaccd2fdd0))
* update zisk to v1.1.0-alpha ([#404](https://github.com/eth-act/ere/issues/404)) ([4a5a1ab](https://github.com/eth-act/ere/commit/4a5a1ab822f496d5cefcd870adb74f9a91dbd6c9))

## [0.15.0](https://github.com/eth-act/ere/compare/v0.14.0...v0.15.0) (2026-08-06)


### Features

* add --ignore-rust-version support ([#396](https://github.com/eth-act/ere/issues/396)) ([7e8e2ba](https://github.com/eth-act/ere/commit/7e8e2ba1001f7776547f0576e4eb49bd0155e0d2))
* add health_timeout to DockerizedzkVMConfig ([#398](https://github.com/eth-act/ere/issues/398)) ([c8d621d](https://github.com/eth-act/ere/commit/c8d621df229526fbab3c8012656c38213e079b50))
* impl zkvm_accelerators.h by openvm guest libs ([#400](https://github.com/eth-act/ere/issues/400)) ([153b092](https://github.com/eth-act/ere/commit/153b092064a11e4c9c031a89940cbb232c98d59d))
* improve openvm zkvm_accelerator impl ([#401](https://github.com/eth-act/ere/issues/401)) ([f50e1d9](https://github.com/eth-act/ere/commit/f50e1d9d7e9cdfef5511dd71018c907d217b7a48))
* update openvm to v2.1.0-preview ([#397](https://github.com/eth-act/ere/issues/397)) ([6bc7dfc](https://github.com/eth-act/ere/commit/6bc7dfc4a02e7c82ca9667a9bd6b7c4723900a6b))


### Bug Fixes

* detect openvm version by crate openvm ([#399](https://github.com/eth-act/ere/issues/399)) ([a146b0c](https://github.com/eth-act/ere/commit/a146b0c65e80c4ac32d0520adfab41ff226b08a1))
* sync Cargo.lock ([#394](https://github.com/eth-act/ere/issues/394)) ([5b038b2](https://github.com/eth-act/ere/commit/5b038b2725fcaff8cff2fef44f20d6457ebe2385))

## [0.14.0](https://github.com/eth-act/ere/compare/v0.13.0...v0.14.0) (2026-07-30)


### Features

* add verification key generation document ([#393](https://github.com/eth-act/ere/issues/393)) ([209b7f3](https://github.com/eth-act/ere/commit/209b7f34c3d694e80b4f98223fa0d20907cde014))
* bump openvm to v2.0 official release ([#389](https://github.com/eth-act/ere/issues/389)) ([1e671da](https://github.com/eth-act/ere/commit/1e671da94655cbcd058d9b43d6819792e77a04d9))
* propagate rustflags ([#391](https://github.com/eth-act/ere/issues/391)) ([58ca85b](https://github.com/eth-act/ere/commit/58ca85beaee2fa8acd31dbf33b90bb765aac9010))


### Bug Fixes

* rebuild zisk image ([#392](https://github.com/eth-act/ere/issues/392)) ([a25f1ae](https://github.com/eth-act/ere/commit/a25f1aed9664c3b63e73ef05360090a4c41da31b))

## [0.13.0](https://github.com/eth-act/ere/compare/v0.12.2...v0.13.0) (2026-07-02)


### Features

* import sp1-libzkevm into ere-platform-sp1 to include zkvm-standards impl ([#388](https://github.com/eth-act/ere/issues/388)) ([968d72e](https://github.com/eth-act/ere/commit/968d72e1ca55e8744ff3517460f0bbd3ee88bd4b))
* openvm v2.0 ([#387](https://github.com/eth-act/ere/issues/387)) ([cb14872](https://github.com/eth-act/ere/commit/cb148727f0a0606f16e91106b7fba9b7a462ef04))
* update sp1 v6.3.0 ([#383](https://github.com/eth-act/ere/issues/383)) ([aea6655](https://github.com/eth-act/ere/commit/aea6655c3fa605e946c61457193eacc3a0ea774e))
* zisk v1.0.0-alpha ([#385](https://github.com/eth-act/ere/issues/385)) ([2505e96](https://github.com/eth-act/ere/commit/2505e96eb9821b7aa561b56eeeddc145baa138fd))

## [0.12.2](https://github.com/eth-act/ere/compare/v0.12.1...v0.12.2) (2026-06-16)


### Bug Fixes

* use patch for ziskos with fixes of precompile impls ([#381](https://github.com/eth-act/ere/issues/381)) ([c5cf11e](https://github.com/eth-act/ere/commit/c5cf11e09efad10dab0630ff748410d541b24293))

## [0.12.1](https://github.com/eth-act/ere/compare/v0.12.0...v0.12.1) (2026-06-08)


### Bug Fixes

* expose setup of zisk cluster client ([#378](https://github.com/eth-act/ere/issues/378)) ([79962c0](https://github.com/eth-act/ere/commit/79962c00d9fe615393f2e0b39dc9b27e47a6aac7))

## [0.12.0](https://github.com/eth-act/ere/compare/v0.11.0...v0.12.0) (2026-06-08)


### Features

* add passes=lower-atomic to zisk customized target compiler ([#371](https://github.com/eth-act/ere/issues/371)) ([224b058](https://github.com/eth-act/ere/commit/224b058a77263670d9c9286a62ab90a4c582108b))
* improve zisk cluster client ([#373](https://github.com/eth-act/ere/issues/373)) ([5e9a70e](https://github.com/eth-act/ere/commit/5e9a70e1436829046d1f04696f53cc9bf6aa1b14))
* retry to survive coordinator down ([#375](https://github.com/eth-act/ere/issues/375)) ([eba2bc3](https://github.com/eth-act/ere/commit/eba2bc32526d4eef1a4d796eae6dc08f649e8963))
* verifier binding c and go ([#377](https://github.com/eth-act/ere/issues/377)) ([658473b](https://github.com/eth-act/ere/commit/658473ba58aeec59022fd33fec1163d62e36cfb5))


### Bug Fixes

* docker build of sp1 and risc0 ([#376](https://github.com/eth-act/ere/issues/376)) ([8230df9](https://github.com/eth-act/ere/commit/8230df91c155269299e4188dec933cfbc283c653))


### Performance Improvements

* add optimized llvm parameters for the zisk target ([#374](https://github.com/eth-act/ere/issues/374)) ([e2023a5](https://github.com/eth-act/ere/commit/e2023a54d0f3a5eac601a92da92862cf96554d95))

## [0.11.0](https://github.com/eth-act/ere/compare/v0.10.0...v0.11.0) (2026-05-21)


### Features

* refactor platform io ([#369](https://github.com/eth-act/ere/issues/369)) ([4b113ca](https://github.com/eth-act/ere/commit/4b113ca46b9d02400c2da8fbc59db07df935ac7c))

## [0.10.0](https://github.com/eth-act/ere/compare/v0.9.1...v0.10.0) (2026-05-20)


### Features

* add verifier benchmark ([#366](https://github.com/eth-act/ere/issues/366)) ([cc9fb07](https://github.com/eth-act/ere/commit/cc9fb07e843420c302b6d227593df4c1625ba6cb))
* extend cuda archs support of published images ([#364](https://github.com/eth-act/ere/issues/364)) ([e360a15](https://github.com/eth-act/ere/commit/e360a1538d55ff9665e65c390c68a96a9458e36f))
* update zisk to v0.18.0 ([#367](https://github.com/eth-act/ere/issues/367)) ([5ca9e05](https://github.com/eth-act/ere/commit/5ca9e05fc479a7ae49d667c04a772b69ba7cff08))
* zisk program vk without prover ([#368](https://github.com/eth-act/ere/issues/368)) ([d9c94a5](https://github.com/eth-act/ere/commit/d9c94a5b1c9161ae0e33f53a977ef3b977991e0a))

## [0.9.1](https://github.com/eth-act/ere/compare/v0.9.0...v0.9.1) (2026-05-12)


### Bug Fixes

* add `shm-size` config for SP1 ([#360](https://github.com/eth-act/ere/issues/360)) ([4bdabee](https://github.com/eth-act/ere/commit/4bdabee0fbbe28717967335b91274ff50c2e838a))

## [0.9.0](https://github.com/eth-act/ere/compare/v0.8.1...v0.9.0) (2026-05-12)


### Features

* add a binary semaphore to ere-server prove endpoint ([#348](https://github.com/eth-act/ere/issues/348)) ([580a70a](https://github.com/eth-act/ere/commit/580a70ae9cb873c21f91db9e282f43a57434de6a))
* add crate `ere-verifier` and test fixture for verifier crates ([#359](https://github.com/eth-act/ere/issues/359)) ([cb84829](https://github.com/eth-act/ere/commit/cb8482925d2fa05fb3ed8c11024834cd0f48b6df))
* finer modules ([#346](https://github.com/eth-act/ere/issues/346)) ([44e91ed](https://github.com/eth-act/ere/commit/44e91ed7c0bd5398d55eb4ce43594ac0f161dd2b))
* fix airbender verifier ([#357](https://github.com/eth-act/ere/issues/357)) ([86cca13](https://github.com/eth-act/ere/commit/86cca13141a4c5128bd5c2bd50ade99868951cb7))
* **provers:** Add optional cycle tracking to proving report ([#358](https://github.com/eth-act/ere/issues/358)) ([918985c](https://github.com/eth-act/ere/commit/918985c07cb66c151f2eb4f28d9527e730c7267b))
* support `--feature` args in `Compiler::compile` ([#355](https://github.com/eth-act/ere/issues/355)) ([073b419](https://github.com/eth-act/ere/commit/073b41993f2262bbaec7ccc05cd2c9d93ebc2f3d))
* update `detect_sdk_version` ([#353](https://github.com/eth-act/ere/issues/353)) ([ef7a4cc](https://github.com/eth-act/ere/commit/ef7a4ccd94cfcd700c3a3058658e0814915cb09e))
* update `sp1` to `v6.1.0` ([#349](https://github.com/eth-act/ere/issues/349)) ([02659ca](https://github.com/eth-act/ere/commit/02659ca3701f9d013ac89fded4aa250c29256fb6))
* update airbender to use sdk ([#347](https://github.com/eth-act/ere/issues/347)) ([ad57b1d](https://github.com/eth-act/ere/commit/ad57b1d74db3c56a7e1413ab29300f38d9a8c864))
* vendor verifier from `openvm-sdk` to avoid pulling in `openvm` as dep ([#356](https://github.com/eth-act/ere/issues/356)) ([2118a31](https://github.com/eth-act/ere/commit/2118a315599a2460c483d8ac119616c4b6700169))
* zisk cluster verify ([#344](https://github.com/eth-act/ere/issues/344)) ([21b40df](https://github.com/eth-act/ere/commit/21b40dfeea610c430ede65be055041ea4117694b))


### Bug Fixes

* zisk sdk install script to pin ziskup ([#354](https://github.com/eth-act/ere/issues/354)) ([e63f6e8](https://github.com/eth-act/ere/commit/e63f6e8713bd429d80fcd188f893e98a17a3574e))

## [0.8.1](https://github.com/eth-act/ere/compare/v0.8.0...v0.8.1) (2026-04-23)


### Features

* add `RecordCancellationLayer` layer to record `cancelled` when client drops ([#340](https://github.com/eth-act/ere/issues/340)) ([36f77bb](https://github.com/eth-act/ere/commit/36f77bb2660bdf08d9f650726217f2ab4a7c4371))


### Bug Fixes

* update deps with known issues ([#342](https://github.com/eth-act/ere/issues/342)) ([9237414](https://github.com/eth-act/ere/commit/9237414f1c9a765833ece7713a4d4d18e2025cc0))


### Miscellaneous Chores

* release 0.8.1 ([#343](https://github.com/eth-act/ere/issues/343)) ([3e5250d](https://github.com/eth-act/ere/commit/3e5250dc59205aa8201f9c3f001fc7b60ef327ad))

## [0.8.0](https://github.com/eth-act/ere/compare/v0.7.0...v0.8.0) (2026-04-22)


### Features

* add `--elf-url` support of `ere-server` ([#333](https://github.com/eth-act/ere/issues/333)) ([a225cde](https://github.com/eth-act/ere/commit/a225cded97173b2a17a56a5b560820712fbaed00))
* add metrics support in `ere-server` ([#335](https://github.com/eth-act/ere/issues/335)) ([7871f1a](https://github.com/eth-act/ere/commit/7871f1a0436db44734e0aeadaa31a8cafbc9032b))
* impl Encode and Decode for Vec&lt;u8&gt; and [u8; N] ([#339](https://github.com/eth-act/ere/issues/339)) ([8cf4e16](https://github.com/eth-act/ere/commit/8cf4e16b01fcc5f8a03e2dd06371efb3eae19f54))
* remove `Compile::Program` ([#331](https://github.com/eth-act/ere/issues/331)) ([008abe1](https://github.com/eth-act/ere/commit/008abe141ec05bed8704564ab57c526c095a832e))
* split zkVM trait into prover and verifier ([#332](https://github.com/eth-act/ere/issues/332)) ([e12e7ba](https://github.com/eth-act/ere/commit/e12e7baae009ec91331791c8400a82b39fdac0f3))
* support multi cuda archs for zisk ([#337](https://github.com/eth-act/ere/issues/337)) ([8401f02](https://github.com/eth-act/ere/commit/8401f025325660ad6d30f0037c54860d897fc7eb))
* update `risc0` to `v3.0.5` and use its latset rust release ([#329](https://github.com/eth-act/ere/issues/329)) ([be21c34](https://github.com/eth-act/ere/commit/be21c3407605aa86e6345a9f0be92dba75171a66))
* use upstream `ziskos` ([#334](https://github.com/eth-act/ere/issues/334)) ([2480381](https://github.com/eth-act/ere/commit/24803815d26aeb276d56cba5313ddc9ecfd69815))


### Bug Fixes

* enable `rustls-tls` for `ere-server` ([#338](https://github.com/eth-act/ere/issues/338)) ([ae2a8b3](https://github.com/eth-act/ere/commit/ae2a8b371525fbee786f2a5cc63e401e2d1c1db9))

## [0.7.0](https://github.com/eth-act/ere/compare/v0.6.1...v0.7.0) (2026-04-07)


### Features

* add `DockerizedzkVMConfig` to allow specify operation timeouts ([#324](https://github.com/eth-act/ere/issues/324)) ([3914a12](https://github.com/eth-act/ere/commit/3914a12f18b5f27807114048ae4829f3e999806b))
* add telementry support for ere-server ([#328](https://github.com/eth-act/ere/issues/328)) ([7a6a471](https://github.com/eth-act/ere/commit/7a6a4716cf639055f9778551877f42177f0c44c4))

## [0.6.1](https://github.com/eth-act/ere/compare/v0.6.0...v0.6.1) (2026-03-28)


### Bug Fixes

* the docker container retry logics ([#318](https://github.com/eth-act/ere/issues/318)) ([e0a0553](https://github.com/eth-act/ere/commit/e0a0553d6dbd9705756f0502de914109d1682847))
* update zisk patch rev to `75957ca` with fix ([#322](https://github.com/eth-act/ere/issues/322)) ([17c78e0](https://github.com/eth-act/ere/commit/17c78e0cf276d881f171112f9e58eba8aa157639))
