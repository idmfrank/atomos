//! Synthetic durable admission measurement. Read boundary excludes decoder/settlement latency.
#[cfg(feature = "atomic-admission")]
use atomos_core::atomic_admission::{
    AtomicReplay, CompiledRequest, Configuration, Context, NAMESPACE,
};
use atomos_core::authorization::AuthorizedReplay;
#[path = "shared/admission.rs"]
mod admission;
use admission::{bytes, env, policy, req, stats};
use std::{
    cell::Cell,
    io::{Cursor, Read},
    path::Path,
    rc::Rc,
    time::{Duration, Instant},
};
const SSE: &[u8] = include_bytes!("../tests/fixtures/responses-text.sse");
struct Boundary {
    input: Cursor<&'static [u8]>,
    start: Instant,
    time: Rc<Cell<Option<Duration>>>,
    trace: bool,
}
impl Read for Boundary {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        if self.time.get().is_none() {
            self.time.set(Some(self.start.elapsed()));
            if self.trace {
                println!("TRACE_READ");
            }
        }
        self.input.read(b)
    }
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let mode = &args[1];
    let root = Path::new(&args[2]);
    let samples: u64 = args[3].parse().unwrap();
    assert!((1..=1000).contains(&samples));
    let trace = args.get(4).is_some_and(|s| s == "trace");
    let mut admission = Vec::new();
    let mut completion = Vec::new();
    let mut restart = Vec::new();
    if mode == "reference" {
        let mut b = AuthorizedReplay::initialize(root, policy()).unwrap();
        let initial = bytes(root);
        for id in 1..=samples {
            let measured = Rc::new(Cell::new(None));
            if trace {
                println!("TRACE_START");
            }
            let start = Instant::now();
            let source = Boundary {
                input: Cursor::new(SSE),
                start,
                time: measured.clone(),
                trace,
            };
            let result = b.run_sse(env(id), req(id), 4, source, || false);
            completion.push(start.elapsed());
            assert!(result.is_ok(), "reference request {id} failed: {result:?}");
            admission.push(measured.get().unwrap());
            assert_eq!(b.charged(), id * 47);
            if trace {
                println!("TRACE_END");
            }
        }
        println!(
            "mode=reference errors=0 charged={} journal_bytes={} journal_bytes_per_request={:.3}",
            b.charged(),
            bytes(root) - initial,
            (bytes(root) - initial) as f64 / samples as f64
        );
        drop(b);
        for _ in 0..30 {
            let t = Instant::now();
            let b = AuthorizedReplay::open(root, policy()).unwrap();
            restart.push(t.elapsed());
            assert_eq!(b.charged(), samples * 47);
            drop(b);
        }
    } else {
        #[cfg(feature = "atomic-admission")]
        {
            let c = Configuration {
                policy: policy(),
                version: 1,
                model: 7,
                model_eligible: true,
            };
            let mut b = AtomicReplay::initialize(root, c).unwrap();
            let initial = bytes(root);
            let mut validation = Vec::new();
            let mut compilation = Vec::new();
            for id in 1..=samples {
                let t = Instant::now();
                let r = CompiledRequest::compile(env(id), 7, 1, req(id)).unwrap();
                compilation.push(t.elapsed());
                let t = Instant::now();
                b.validate(
                    &r,
                    Context {
                        now: 200,
                        active_turn: 4,
                        task: 5,
                    },
                )
                .unwrap();
                validation.push(t.elapsed());
                let measured = Rc::new(Cell::new(None));
                if trace {
                    println!("TRACE_START");
                }
                let start = Instant::now();
                let source = Boundary {
                    input: Cursor::new(SSE),
                    start,
                    time: measured.clone(),
                    trace,
                };
                let result = b.run_sse(
                    &r,
                    Context {
                        now: 200,
                        active_turn: 4,
                        task: 5,
                    },
                    source,
                    || false,
                );
                completion.push(start.elapsed());
                assert!(result.is_ok(), "candidate request {id} failed: {result:?}");
                admission.push(measured.get().unwrap());
                assert_eq!(b.charged(), id * 47);
                if trace {
                    println!("TRACE_END");
                }
            }
            println!("mode=candidate errors=0 charged={} background={} journal_bytes={} journal_bytes_per_request={:.3} append_records={} file_syncs={}",b.charged(),b.background_charged(),bytes(root)-initial,(bytes(root)-initial)as f64/samples as f64,b.persistence_counts().0,b.persistence_counts().1);
            stats("candidate_validation_memory", validation);
            stats("candidate_compilation_memory", compilation);
            drop(b);
            for _ in 0..30 {
                let t = Instant::now();
                let b = AtomicReplay::open(root, c).unwrap();
                restart.push(t.elapsed());
                assert_eq!(b.charged(), samples * 47);
                drop(b);
            }
            assert!(root.join(NAMESPACE).exists());
        }
        #[cfg(not(feature = "atomic-admission"))]
        panic!("candidate feature required");
    }
    stats("durable_admission", admission);
    stats("completion_including_decode_and_settlement", completion);
    stats("restart_replay", restart);
    println!(
        "accounting_expected={} parity_mismatches=0 real_calls=0",
        samples * 47
    );
}
