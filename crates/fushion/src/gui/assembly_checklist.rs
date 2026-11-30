//! The five-stage assembly checklist shown on Instructions.
//!
//! The checklist belongs to the session folder, so closing the app, switching
//! tabs or opening the same session later keeps the stages the user finished.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub(super) const STEP_COUNT: u8 = 5;

const CHECKLIST_FILE: &str = "r05-assembly-checklist.json";
const STEP_COUNT_USIZE: usize = STEP_COUNT as usize;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    /// Finished stages, numbered from 1. Unknown or duplicate numbers are ignored
    /// when the file is read.
    done: Vec<u8>,
}

#[derive(Default)]
pub(super) struct AssemblyChecklist {
    session: Option<PathBuf>,
    done: [bool; STEP_COUNT_USIZE],
    error: Option<String>,
}

impl AssemblyChecklist {
    /// Load the checklist for `session`. Returns whether the session changed, so
    /// callers can tell a fresh load from the every-frame no-op.
    pub fn set_session(&mut self, session: &Path) -> bool {
        if self.session.as_deref() == Some(session) {
            return false;
        }
        self.session = Some(session.to_owned());
        self.done = [false; STEP_COUNT_USIZE];
        self.error = None;
        match std::fs::File::open(session.join(CHECKLIST_FILE)) {
            Ok(file) => match serde_json::from_reader::<_, Saved>(file) {
                Ok(saved) => {
                    for step in saved.done {
                        if (1..=STEP_COUNT).contains(&step) {
                            self.done[usize::from(step - 1)] = true;
                        }
                    }
                }
                Err(error) => {
                    self.error = Some(format!("Could not read the assembly checklist: {error}"));
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                self.error = Some(format!("Could not open the assembly checklist: {error}"));
            }
        }
        true
    }

    pub fn done_count(&self) -> usize {
        self.done.iter().filter(|done| **done).count()
    }

    pub fn all_done(&self) -> bool {
        self.done.iter().all(|done| *done)
    }

    pub fn is_done(&self, step: u8) -> bool {
        (1..=STEP_COUNT)
            .contains(&step)
            .then(|| self.done[usize::from(step - 1)])
            .unwrap_or(false)
    }

    /// Mark one stage done or not done, and write it to the session at once.
    pub fn toggle(&mut self, step: u8) {
        if !(1..=STEP_COUNT).contains(&step) {
            return;
        }
        let slot = &mut self.done[usize::from(step - 1)];
        *slot = !*slot;
        self.save();
    }

    /// Clear every stage, for assembling the same kit again.
    pub fn reset(&mut self) {
        self.done = [false; STEP_COUNT_USIZE];
        self.save();
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    fn save(&mut self) {
        let Some(session) = &self.session else { return };
        let saved = Saved {
            done: self
                .done
                .iter()
                .enumerate()
                .filter_map(|(index, done)| done.then_some(index as u8 + 1))
                .collect(),
        };
        let result = (|| -> anyhow::Result<()> {
            let mut output = tempfile::NamedTempFile::new_in(session)?;
            serde_json::to_writer(&mut output, &saved)?;
            output.persist(session.join(CHECKLIST_FILE))?;
            Ok(())
        })();
        self.error = result
            .err()
            .map(|error| format!("Could not save the assembly checklist: {error:#}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finished_stages_survive_a_new_checklist_instance() {
        let folder = tempfile::tempdir().unwrap();
        let mut checklist = AssemblyChecklist::default();
        assert!(checklist.set_session(folder.path()));
        checklist.toggle(1);
        checklist.toggle(3);
        assert_eq!(checklist.done_count(), 2);
        assert!(checklist.is_done(1));
        assert!(!checklist.is_done(2));
        assert!(checklist.is_done(3));

        let mut reopened = AssemblyChecklist::default();
        reopened.set_session(folder.path());
        assert_eq!(reopened.done_count(), 2);
        assert!(reopened.is_done(1));
        assert!(!reopened.is_done(2));
        assert!(reopened.is_done(3));
    }

    #[test]
    fn all_done_only_after_every_stage_and_reset_clears_it() {
        let folder = tempfile::tempdir().unwrap();
        let mut checklist = AssemblyChecklist::default();
        checklist.set_session(folder.path());
        for step in 1..=STEP_COUNT {
            assert!(!checklist.all_done());
            checklist.toggle(step);
        }
        assert!(checklist.all_done());
        assert_eq!(checklist.done_count(), usize::from(STEP_COUNT));

        checklist.reset();
        assert!(!checklist.all_done());
        assert_eq!(checklist.done_count(), 0);
    }

    #[test]
    fn out_of_range_and_duplicate_saved_steps_are_ignored() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join(CHECKLIST_FILE), br#"{"done":[2,2,9,0]}"#).unwrap();
        let mut checklist = AssemblyChecklist::default();
        checklist.set_session(folder.path());
        assert_eq!(checklist.done_count(), 1);
        assert!(checklist.is_done(2));
        assert!(!checklist.is_done(9));
        assert!(checklist.error().is_none());
    }

    #[test]
    fn switching_sessions_does_not_leak_finished_stages() {
        let one = tempfile::tempdir().unwrap();
        let two = tempfile::tempdir().unwrap();
        let mut checklist = AssemblyChecklist::default();
        checklist.set_session(one.path());
        checklist.toggle(1);
        checklist.set_session(two.path());
        assert_eq!(checklist.done_count(), 0);
        checklist.set_session(one.path());
        assert!(checklist.is_done(1));
    }
}
