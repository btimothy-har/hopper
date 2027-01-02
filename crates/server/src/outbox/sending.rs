//! Sends the texts that the person approved: starts the command of each when its time has come, beside everything else,
//! and hands the store what came of it. How a text stands is decided by the store alone.

use crate::log::Log;
use crate::machine::Machine;
use hopper_domain::outbox::{Outcome, STOP_FOR, Unsure};
use hopper_store::{DueText, Store, StoreError};
use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use tokio::sync::watch;

/// How often to look whether something changed or the time of a text has come.
const NAP: Duration = Duration::from_millis(200);
/// How long a store that failed is left alone.
const PAUSE: Duration = if cfg!(test) {
    Duration::from_millis(5)
} else {
    Duration::from_secs(5)
};

type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// Sends whatever is due until the server stops. Each change in the store may have made something due.
pub(crate) fn keep_sending(
    mut sending: Sending,
    log: Arc<Log>,
    mut changed: watch::Receiver<u64>,
    stopping: watch::Receiver<bool>,
) {
    thread::spawn(move || {
        let mut is_behind = true;
        while !*stopping.borrow() {
            if is_behind || changed.has_changed().unwrap_or(false) {
                changed.borrow_and_update();
                let looked = sending.look();
                is_behind = looked.is_err();
                if let Err(why) = looked {
                    log.failed("a look at the texts to send", &why.to_string());
                    thread::sleep(PAUSE);
                }
            }
            sending.start_due();
            thread::sleep(NAP);
        }
    });
}

/// The texts that wait for their start.
pub(crate) struct Sending {
    pub(crate) sender: Sender,
    due: Vec<DueText>,
    /// Those that a thread is at, by the text and its approval, so that no shell is asked twice for one. That none is
    /// sent twice is the store's doing.
    begun: Arc<Mutex<HashSet<(i64, u32)>>>,
}

/// What a thread needs to send one text. The server does not wait for a command when it stops, so this holds on to no
/// store, or that could not be closed.
#[derive(Clone)]
pub(crate) struct Sender {
    store: Weak<Store>,
    machine: Arc<dyn Machine>,
    stopping: watch::Receiver<bool>,
    clock: Clock,
}

impl Sending {
    /// Settles first what the last server left: nothing of that goes on.
    pub fn new(
        store: &Arc<Store>,
        machine: Arc<dyn Machine>,
        stopping: watch::Receiver<bool>,
        clock: Clock,
    ) -> Result<Self, StoreError> {
        store.interrupt_sendings(clock())?;
        Ok(Self {
            sender: Sender {
                store: Arc::downgrade(store),
                machine,
                stopping,
                clock,
            },
            due: Vec::new(),
            begun: Arc::default(),
        })
    }

    /// Learns from the store what waits.
    pub fn look(&mut self) -> Result<(), StoreError> {
        if let Some(store) = self.sender.store.upgrade() {
            self.due = store.due_texts()?;
        }
        Ok(())
    }

    /// Starts each text whose time has come, on a thread of its own.
    pub fn start_due(&self) -> Vec<JoinHandle<()>> {
        let now = (self.sender.clock)();
        // By a clock that was put back the yes is still to come. The store then has the text wait for the person.
        let is_time = |due: &&DueText| now >= due.at || now < due.at.saturating_sub(STOP_FOR);
        let due = self.due.iter().filter(is_time);
        let new = due.filter(|due| lock(&self.begun).insert((due.text, due.approval)));
        let started = new.map(|due| {
            let (sender, due, begun) = (self.sender.clone(), due.clone(), Arc::clone(&self.begun));
            thread::spawn(move || {
                sender.send(&due);
                lock(&begun).remove(&(due.text, due.approval));
            })
        });
        started.collect()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Sender {
    fn send(&self, due: &DueText) {
        // Before the start is noted: the shell may take seconds, and until then the person can stop the text, and a
        // server that ends has sent nothing.
        let env = self.machine.env_afresh();
        if *self.stopping.borrow() {
            return;
        }
        let start = |store: &Store| store.start_sending(due.text, due.approval, (self.clock)());
        let Some(Some(what)) = self.once_it_answers(start) else {
            return;
        };
        let outcome = match env {
            // A text must never be on its way for as long as the server runs, whatever went wrong with it.
            Ok(env) => catch_unwind(AssertUnwindSafe(|| {
                self.machine.send(&what.command, &what.input, &env)
            }))
            .unwrap_or_else(|_| Outcome::Lost {
                because: Unsure::CutOff,
                said: "Hopper itself failed while the command ran".to_owned(),
            }),
            Err(why) => Outcome::NotStarted { why },
        };
        self.once_it_answers(|store| {
            store.end_sending(due.text, due.approval, outcome.clone(), (self.clock)())
        });
    }

    /// Asks a store that fails again until it answers. Nothing when it refuses, or is there no more.
    pub(crate) fn once_it_answers<T>(
        &self,
        ask: impl Fn(&Store) -> Result<T, StoreError>,
    ) -> Option<T> {
        loop {
            match ask(&*self.store.upgrade()?) {
                Ok(answer) => return Some(answer),
                Err(StoreError::Refused(_)) => return None,
                Err(StoreError::Broken(_)) => thread::sleep(PAUSE),
            }
        }
    }
}
