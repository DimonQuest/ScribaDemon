use scribademon::Vosk;
use std::{
    path::PathBuf,
    sync::{mpsc, OnceLock},
    thread,
    time::Duration,
};

pub type Cache = Option<(PathBuf, Vosk)>;

fn serve<T>(rx: mpsc::Receiver<EventFor<T>>) {
    let mut cached = None;
    let mut idle = Some(Duration::from_secs(300));
    loop {
        if idle == Some(Duration::ZERO) {
            cached = None;
        }
        let event = match idle.filter(|_| cached.is_some()) {
            Some(delay) => match rx.recv_timeout(delay) {
                Ok(job) => job,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    cached = None;
                    continue;
                }
                Err(_) => return,
            },
            None => match rx.recv() {
                Ok(job) => job,
                Err(_) => return,
            },
        };
        match event {
            EventFor::Run(job) => job(&mut cached),
            EventFor::Policy(next) => idle = next,
        }
    }
}

enum EventFor<T> {
    Run(Box<dyn FnOnce(&mut Option<T>) + Send>),
    Policy(Option<Duration>),
}

type Message = EventFor<(PathBuf, Vosk)>;
fn sender() -> &'static mpsc::Sender<Message> {
    static SENDER: OnceLock<mpsc::Sender<Message>> = OnceLock::new();
    SENDER.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        // Keep Vosk handles and all decoders on one thread for their full lifetime.
        thread::spawn(move || serve(rx));
        tx
    })
}

pub fn run<T: Send + 'static>(
    job: impl FnOnce(&mut Cache) -> Result<T, &'static str> + Send + 'static,
) -> Result<T, &'static str> {
    let (tx, rx) = mpsc::channel();
    sender()
        .send(EventFor::Run(Box::new(move |cache| {
            let _ = tx.send(job(cache));
        })))
        .map_err(|_| "runtime")?;
    rx.recv().map_err(|_| "runtime")?
}

#[tauri::command]
pub fn set_retention(minutes: Option<u32>) -> Result<(), &'static str> {
    if minutes.is_some_and(|m| m > 60) {
        return Err("invalid");
    }
    sender()
        .send(EventFor::Policy(
            minutes.map(|m| Duration::from_secs(m as u64 * 60)),
        ))
        .map_err(|_| "runtime")
}

#[test]
fn keep_until_immediate_or_timed_release() {
    let (tx, rx) = mpsc::channel::<EventFor<u8>>();
    let worker = thread::spawn(move || serve(rx));
    tx.send(EventFor::Policy(None)).unwrap();
    tx.send(EventFor::Run(Box::new(|cache| *cache = Some(7))))
        .unwrap();
    tx.send(EventFor::Run(Box::new(|cache| assert_eq!(*cache, Some(7)))))
        .unwrap();
    tx.send(EventFor::Policy(Some(Duration::ZERO))).unwrap();
    tx.send(EventFor::Run(Box::new(|cache| assert!(cache.is_none()))))
        .unwrap();
    drop(tx);
    worker.join().unwrap();
}
