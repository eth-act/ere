use std::{
    net::{Ipv4Addr, SocketAddr},
    sync::Arc,
    time::{Duration, Instant},
};

use anyhow::{Context, Error};
use ere_compiler_core::Elf;
use ere_prover_core::{
    CostEstimation, CostProfile, Input, Proof, ProverResource, PublicValues,
    codec::{Decode, Encode},
    zkVMProver,
};
use ere_server_api::{
    ExecuteEstimatedCostOk, ExecuteEstimatedCostRequest, ExecuteEstimatedCostResponse, ExecuteOk,
    ExecuteRequest, ExecuteResponse, PreprocessOk, PreprocessRequest, PreprocessResponse,
    ProfileOk, ProfileRequest, ProfileResponse, ProgramVkOk, ProgramVkRequest, ProgramVkResponse,
    ProveAnyExitCodeOk, ProveAnyExitCodeResponse, ProveOk, ProveRequest, ProveResponse, SetupOk,
    SetupRequest, SetupResponse, VerifyAnyExitCodeOk, VerifyAnyExitCodeResponse, VerifyOk,
    VerifyRequest, VerifyResponse, ZkvmService,
    execute_estimated_cost_response::Result as ExecuteEstimatedCostResult,
    execute_response::Result as ExecuteResult, preprocess_response::Result as PreprocessResult,
    profile_response::Result as ProfileResult, program_vk_response::Result as ProgramVkResult,
    prove_any_exit_code_response::Result as ProveAnyExitCodeResult,
    prove_response::Result as ProveResult, router, setup_response::Result as SetupResult,
    verify_any_exit_code_response::Result as VerifyAnyExitCodeResult,
    verify_response::Result as VerifyResult,
};
use parking_lot::Mutex;
use tokio::{
    net::TcpListener,
    signal::unix::{SignalKind, signal},
    sync::{RwLock, Semaphore},
};
use tower::ServiceBuilder;
use tower_http::{catch_panic::CatchPanicLayer, trace::TraceLayer};
use tracing::info;
use twirp::{
    Request, Response, Router,
    async_trait::async_trait,
    axum::{self, extract::State, middleware, routing::get},
    internal, invalid_argument,
    reqwest::StatusCode,
    server::not_found_handler,
};

use crate::{NewProver, metrics, otel};

pub async fn run<P: 'static + zkVMProver + Send + Sync>(
    new_prover: NewProver<P>,
    port: u16,
    elf: Elf,
    resource: ProverResource,
    prove_timeout: Option<Duration>,
) -> Result<(), Error> {
    let resource_kind = resource.kind();
    let zkvm = crate::construct_zkvm(new_prover, elf, resource)?;
    info!("initialized zkVMProver with {resource_kind} prover");

    let metrics_handle = metrics::init(zkvm.name(), zkvm.sdk_version())
        .context("failed to install metrics recorder")?;
    metrics::spawn_upkeep(metrics_handle.clone());

    let prove_state = Arc::new(ProveState::new(prove_timeout));
    let server = Arc::new(zkVMServer::new(zkvm, Arc::clone(&prove_state)));

    let api_middleware = ServiceBuilder::new()
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(otel::trace_layer_make_span)
                .on_request(())
                .on_response(otel::trace_layer_on_response)
                .on_failure(otel::trace_layer_on_failure),
        )
        .layer(otel::RecordCancellationLayer)
        .layer(middleware::from_fn(metrics::middleware))
        .layer(CatchPanicLayer::new());

    let app = Router::new()
        .nest("/twirp", router(server))
        .fallback(not_found_handler)
        .layer(api_middleware)
        .route("/metrics", get(metrics::handler).with_state(metrics_handle))
        .route("/health", get(health_handler).with_state(prove_state));

    let addr = SocketAddr::new(Ipv4Addr::UNSPECIFIED.into(), port);
    let tcp_listener = TcpListener::bind(addr).await?;

    info!("listening on {}", addr);

    axum::serve(tcp_listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    info!("shutdown gracefully");

    Ok(())
}

/// Shared state for the prove endpoint. Holds when the currently-running prove started and the
/// prove timeout above which `/health` reports the server unhealthy. A `None` started timestamp
/// means no prove is in flight. `is_timeout` is always `false` when no timeout is configured.
pub struct ProveState {
    started_at: Mutex<Option<Instant>>,
    prove_timeout: Option<Duration>,
}

impl ProveState {
    pub fn new(prove_timeout: Option<Duration>) -> Self {
        Self {
            started_at: Mutex::new(None),
            prove_timeout,
        }
    }

    /// Returns `true` if a prove has been running longer than the configured timeout.
    pub fn is_timeout(&self) -> bool {
        let Some(timeout) = self.prove_timeout else {
            return false;
        };
        match *self.started_at.lock() {
            Some(started) => started.elapsed() > timeout,
            None => false,
        }
    }
}

/// Guard for an in-flight prove. Set on construction, cleared on `Drop`.
struct ProveInFlight {
    state: Arc<ProveState>,
}

impl ProveInFlight {
    fn new(state: Arc<ProveState>) -> Self {
        *state.started_at.lock() = Some(Instant::now());
        Self { state }
    }
}

impl Drop for ProveInFlight {
    fn drop(&mut self) {
        *self.state.started_at.lock() = None;
    }
}

/// zkVMProver server that handles the request by forwarding to the underlying [`zkVMProver`]
/// implementation methods.
///
/// `prove` is gated by a binary [`Semaphore`] so only one prove runs at a time. Requests queue in
/// FIFO order, dropping a request future before the permit is acquired removes that waiter from
/// the queue.
///
/// `execute`, `execute_estimated_cost`, `profile` and `verify` are assumed concurrent-safe for the
/// underlying implementation. A backend that needs a bound applies its own.
///
/// `setup` and `preprocess` wait for the calls in progress, because both write the disk caches.
#[allow(non_camel_case_types)]
pub struct zkVMServer<T> {
    zkvm: Arc<RwLock<T>>,
    prove_sem: Arc<Semaphore>,
    prove_state: Arc<ProveState>,
}

impl<T: 'static + zkVMProver + Send + Sync> zkVMServer<T> {
    pub fn new(zkvm: T, prove_state: Arc<ProveState>) -> Self {
        Self {
            zkvm: Arc::new(RwLock::new(zkvm)),
            prove_sem: Arc::new(Semaphore::new(1)),
            prove_state,
        }
    }

    async fn setup(&self, elf: Elf) -> anyhow::Result<Vec<u8>> {
        let mut zkvm = Arc::clone(&self.zkvm).write_owned().await;
        tokio::task::spawn_blocking(move || {
            zkvm.setup(elf)?;
            zkvm.program_vk()
                .encode_to_vec()
                .map_err(|err| anyhow::anyhow!("failed to encode program_vk: {err:?}"))
        })
        .await
        .context("setup panicked")?
    }

    async fn preprocess(&self) -> anyhow::Result<()> {
        let zkvm = Arc::clone(&self.zkvm).write_owned().await;
        tokio::task::spawn_blocking(move || Ok(zkvm.preprocess()?))
            .await
            .context("preprocess panicked")?
    }

    async fn execute(&self, input: Input) -> anyhow::Result<(PublicValues, Duration)> {
        let zkvm = Arc::clone(&self.zkvm).read_owned().await;
        tokio::task::spawn_blocking(move || Ok(zkvm.execute(&input)?))
            .await
            .context("execute panicked")?
    }

    async fn execute_estimated_cost(
        &self,
        input: Input,
    ) -> anyhow::Result<(PublicValues, CostEstimation)> {
        let zkvm = Arc::clone(&self.zkvm).read_owned().await;
        tokio::task::spawn_blocking(move || Ok(zkvm.execute_estimated_cost(&input)?))
            .await
            .context("execute_estimated_cost panicked")?
    }

    async fn profile(&self, input: Input) -> anyhow::Result<(PublicValues, CostProfile)> {
        let zkvm = Arc::clone(&self.zkvm).read_owned().await;
        tokio::task::spawn_blocking(move || Ok(zkvm.profile(&input)?))
            .await
            .context("profile panicked")?
    }

    /// Runs `prove`, which is [`zkVMProver::prove`] or [`zkVMProver::prove_any_exit_code`], one
    /// at a time.
    async fn prove<R: 'static + Send>(
        &self,
        input: Input,
        prove: fn(&T, &Input) -> Result<R, T::Error>,
    ) -> anyhow::Result<R> {
        let permit = Arc::clone(&self.prove_sem)
            .acquire_owned()
            .await
            .context("prove semaphore closed unexpectedly")?;

        let zkvm = Arc::clone(&self.zkvm).read_owned().await;
        let prove_state = Arc::clone(&self.prove_state);
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let _in_flight = ProveInFlight::new(prove_state);
            Ok(prove(&zkvm, &input)?)
        })
        .await
        .context("prove panicked")?
    }

    /// Runs `verify`, which is [`zkVMProver::verify`] or [`zkVMProver::verify_any_exit_code`].
    async fn verify<R: 'static + Send>(
        &self,
        proof: Proof<T>,
        verify: fn(&T, &Proof<T>) -> Result<R, T::Error>,
    ) -> anyhow::Result<R> {
        let zkvm = Arc::clone(&self.zkvm).read_owned().await;
        tokio::task::spawn_blocking(move || Ok(verify(&zkvm, &proof)?))
            .await
            .context("verify panicked")?
    }
}

#[async_trait]
impl<T: 'static + zkVMProver + Send + Sync> ZkvmService for zkVMServer<T> {
    async fn setup(
        &self,
        request: Request<SetupRequest>,
    ) -> twirp::Result<Response<SetupResponse>> {
        let SetupRequest { elf } = request.into_body();

        let start = Instant::now();
        let result = self.setup(Elf(elf)).await;
        metrics::record_setup(&result, start.elapsed());

        let result = match result {
            Ok(program_vk) => SetupResult::Ok(SetupOk { program_vk }),
            Err(err) => SetupResult::Err(err.to_string()),
        };

        Ok(Response::new(SetupResponse {
            result: Some(result),
        }))
    }

    async fn preprocess(
        &self,
        _: Request<PreprocessRequest>,
    ) -> twirp::Result<Response<PreprocessResponse>> {
        let result = match self.preprocess().await {
            Ok(()) => PreprocessResult::Ok(PreprocessOk {}),
            Err(err) => PreprocessResult::Err(err.to_string()),
        };

        Ok(Response::new(PreprocessResponse {
            result: Some(result),
        }))
    }

    async fn execute(
        &self,
        request: Request<ExecuteRequest>,
    ) -> twirp::Result<Response<ExecuteResponse>> {
        let ExecuteRequest {
            input_stdin: stdin,
            input_proofs: proofs,
        } = request.into_body();

        let input = Input { stdin, proofs };

        let start = Instant::now();
        let result = self.execute(input).await;
        metrics::record_execute(&result, start.elapsed());

        let result = match result {
            Ok((public_values, duration)) => ExecuteResult::Ok(ExecuteOk {
                public_values: public_values.into(),
                duration_nanos: duration.as_nanos() as u64,
            }),
            Err(err) => ExecuteResult::Err(err.to_string()),
        };

        Ok(Response::new(ExecuteResponse {
            result: Some(result),
        }))
    }

    async fn execute_estimated_cost(
        &self,
        request: Request<ExecuteEstimatedCostRequest>,
    ) -> twirp::Result<Response<ExecuteEstimatedCostResponse>> {
        let ExecuteEstimatedCostRequest {
            input_stdin: stdin,
            input_proofs: proofs,
        } = request.into_body();

        let input = Input { stdin, proofs };

        let start = Instant::now();
        let result = self.execute_estimated_cost(input).await;
        metrics::record_execute_estimated_cost(&result, start.elapsed());

        let result = match result {
            Ok((public_values, estimation)) => {
                ExecuteEstimatedCostResult::Ok(ExecuteEstimatedCostOk {
                    public_values: public_values.into(),
                    cost: estimation.cost.into_iter().collect(),
                })
            }
            Err(err) => ExecuteEstimatedCostResult::Err(err.to_string()),
        };

        Ok(Response::new(ExecuteEstimatedCostResponse {
            result: Some(result),
        }))
    }

    async fn profile(
        &self,
        request: Request<ProfileRequest>,
    ) -> twirp::Result<Response<ProfileResponse>> {
        let ProfileRequest {
            input_stdin: stdin,
            input_proofs: proofs,
        } = request.into_body();

        let input = Input { stdin, proofs };

        let start = Instant::now();
        let result = self.profile(input).await;
        metrics::record_profile(&result, start.elapsed());

        let result = match result {
            Ok((public_values, profile)) => ProfileResult::Ok(ProfileOk {
                public_values: public_values.into(),
                pprof: profile.to_pb(),
                peak_stack_bytes: profile.peak_stack_bytes,
                peak_heap_bytes: profile.peak_heap_bytes,
            }),
            Err(err) => ProfileResult::Err(err.to_string()),
        };

        Ok(Response::new(ProfileResponse {
            result: Some(result),
        }))
    }

    async fn prove(
        &self,
        request: Request<ProveRequest>,
    ) -> twirp::Result<Response<ProveResponse>> {
        let ProveRequest {
            input_stdin: stdin,
            input_proofs: proofs,
        } = request.into_body();

        let input = Input { stdin, proofs };

        let start = Instant::now();
        let result = self.prove(input, T::prove).await;
        metrics::record_prove(&result, start.elapsed());

        let result = match result {
            Ok((public_values, proof, duration)) => {
                let proof = proof
                    .encode_to_vec()
                    .map_err(|err| internal(format!("failed to encode proof: {err:?}")))?;
                metrics::record_prove_proof_bytes(proof.len());
                ProveResult::Ok(ProveOk {
                    public_values: public_values.into(),
                    proof,
                    duration_nanos: duration.as_nanos() as u64,
                })
            }
            Err(err) => ProveResult::Err(err.to_string()),
        };

        Ok(Response::new(ProveResponse {
            result: Some(result),
        }))
    }

    async fn prove_any_exit_code(
        &self,
        request: Request<ProveRequest>,
    ) -> twirp::Result<Response<ProveAnyExitCodeResponse>> {
        let ProveRequest {
            input_stdin: stdin,
            input_proofs: proofs,
        } = request.into_body();

        let input = Input { stdin, proofs };

        let start = Instant::now();
        let result = self.prove(input, T::prove_any_exit_code).await;
        metrics::record_prove(&result, start.elapsed());

        let result = match result {
            Ok((exit_code, public_values, proof, duration)) => {
                let proof = proof
                    .encode_to_vec()
                    .map_err(|err| internal(format!("failed to encode proof: {err:?}")))?;
                metrics::record_prove_proof_bytes(proof.len());
                ProveAnyExitCodeResult::Ok(ProveAnyExitCodeOk {
                    exit_code: exit_code.0,
                    public_values: public_values.into(),
                    proof,
                    duration_nanos: duration.as_nanos() as u64,
                })
            }
            Err(err) => ProveAnyExitCodeResult::Err(err.to_string()),
        };

        Ok(Response::new(ProveAnyExitCodeResponse {
            result: Some(result),
        }))
    }

    async fn verify(
        &self,
        request: Request<VerifyRequest>,
    ) -> twirp::Result<Response<VerifyResponse>> {
        let request = request.into_body();

        let proof = Proof::<T>::decode_from_slice(&request.proof)
            .map_err(|err| invalid_argument(format!("failed to decode proof: {err:?}")))?;

        let start = Instant::now();
        let result = self.verify(proof, T::verify).await;
        metrics::record_verify(&result, start.elapsed());

        let result = match result {
            Ok(public_values) => VerifyResult::Ok(VerifyOk {
                public_values: public_values.into(),
            }),
            Err(err) => VerifyResult::Err(err.to_string()),
        };

        Ok(Response::new(VerifyResponse {
            result: Some(result),
        }))
    }

    async fn verify_any_exit_code(
        &self,
        request: Request<VerifyRequest>,
    ) -> twirp::Result<Response<VerifyAnyExitCodeResponse>> {
        let request = request.into_body();

        let proof = Proof::<T>::decode_from_slice(&request.proof)
            .map_err(|err| invalid_argument(format!("failed to decode proof: {err:?}")))?;

        let start = Instant::now();
        let result = self.verify(proof, T::verify_any_exit_code).await;
        metrics::record_verify(&result, start.elapsed());

        let result = match result {
            Ok((exit_code, public_values)) => VerifyAnyExitCodeResult::Ok(VerifyAnyExitCodeOk {
                exit_code: exit_code.0,
                public_values: public_values.into(),
            }),
            Err(err) => VerifyAnyExitCodeResult::Err(err.to_string()),
        };

        Ok(Response::new(VerifyAnyExitCodeResponse {
            result: Some(result),
        }))
    }

    async fn program_vk(
        &self,
        _: Request<ProgramVkRequest>,
    ) -> twirp::Result<Response<ProgramVkResponse>> {
        let result = match self.zkvm.read().await.program_vk().encode_to_vec() {
            Ok(program_vk) => ProgramVkResult::Ok(ProgramVkOk { program_vk }),
            Err(err) => ProgramVkResult::Err(format!("failed to encode program_vk: {err:?}")),
        };

        Ok(Response::new(ProgramVkResponse {
            result: Some(result),
        }))
    }
}

async fn health_handler(State(state): State<Arc<ProveState>>) -> StatusCode {
    if state.is_timeout() {
        StatusCode::SERVICE_UNAVAILABLE
    } else {
        StatusCode::OK
    }
}

async fn shutdown_signal() {
    let mut sigint = signal(SignalKind::interrupt()).expect("SIGINT should be enabled");
    let mut sigterm = signal(SignalKind::terminate()).expect("SIGTERM should be enabled");
    tokio::select! {
        _ = sigint.recv() => info!("received SIGINT"),
        _ = sigterm.recv() => info!("received SIGTERM"),
    }
}
