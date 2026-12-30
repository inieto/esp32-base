//! How a device gets into the WiFi of a home, and what it does when it cannot.
//!
//! It only decides. The hotspot and the home are never on at the same time, so both can use the same
//! addresses.

use core::time::Duration;

/// Without the home network for this long, the device opens its hotspot. Then it takes turns.
pub const RESCUE_AFTER: Duration = Duration::from_mins(5);

/// Why the device could not join a network.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// The network rejected the password.
    WrongPassword,
    /// There is no such network in range.
    NotFound,
    /// Anything else, such as a router that does not answer.
    Other,
}

/// Something that happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Time went by.
    Tick {
        /// Since the previous one.
        elapsed: Duration,
        /// Whether someone is connected to the hotspot.
        guests: bool,
    },
    /// Someone chose a network in the setup page.
    Chosen,
    /// The device is in the network.
    Joined,
    /// It could not join, or it lost the network.
    Failed(Problem),
    /// Someone held the button.
    ButtonHeld,
}

/// What to do about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Create the hotspot of the device, with the setup page.
    OpenHotspot,
    /// Close the hotspot and join the network that someone chose.
    JoinChosen,
    /// Close the hotspot and join the saved network.
    JoinSaved,
    /// Save the network that someone chose: it works.
    SaveChosen,
    /// Erase what is saved and start again as a new device.
    Forget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Hotspot,
    JoiningChosen,
    JoiningSaved,
    Online,
}

/// Decides when the device has a hotspot and which network it joins.
#[derive(Debug)]
pub struct Setup {
    state: State,
    saved: bool,
    problem: Option<Problem>,
    waited: Duration,
}

impl Setup {
    /// Starts, with what to do first.
    #[must_use]
    pub fn start(saved: bool) -> (Self, Action) {
        let (state, action) = if saved {
            (State::JoiningSaved, Action::JoinSaved)
        } else {
            (State::Hotspot, Action::OpenHotspot)
        };
        let setup = Self {
            state,
            saved,
            problem: None,
            waited: Duration::ZERO,
        };
        (setup, action)
    }

    /// Starts after a long time without the saved network: one more try, and then the hotspot.
    #[must_use]
    pub fn rescue() -> (Self, Action) {
        let (mut setup, action) = Self::start(true);
        setup.waited = RESCUE_AFTER;
        (setup, action)
    }

    /// What went wrong the last time, to show it in the setup page.
    #[must_use]
    pub fn problem(&self) -> Option<Problem> {
        self.problem
    }

    /// Whether the device is in the network of the home.
    #[must_use]
    pub fn is_online(&self) -> bool {
        self.state == State::Online
    }

    /// Decides what to do about an event.
    pub fn handle(&mut self, event: Event) -> Option<Action> {
        match (self.state, event) {
            (_, Event::ButtonHeld) => Some(Action::Forget),
            (State::Hotspot, Event::Chosen) => {
                self.problem = None;
                Some(self.go(State::JoiningChosen, Action::JoinChosen))
            }
            (State::JoiningChosen, Event::Joined) => {
                self.saved = true;
                Some(self.go(State::Online, Action::SaveChosen))
            }
            (State::JoiningChosen, Event::Failed(problem)) => Some(self.open_hotspot(problem)),
            (State::JoiningSaved, Event::Joined) => {
                self.problem = None;
                self.state = State::Online;
                None
            }
            (State::JoiningSaved, Event::Failed(problem)) if self.waited >= RESCUE_AFTER => {
                Some(self.open_hotspot(problem))
            }
            (State::JoiningSaved, Event::Failed(_)) => Some(Action::JoinSaved),
            (State::Online, Event::Failed(_)) => {
                Some(self.go(State::JoiningSaved, Action::JoinSaved))
            }
            (State::JoiningSaved, Event::Tick { elapsed, .. }) => {
                self.waited = self.waited.saturating_add(elapsed);
                None
            }
            (State::Hotspot, Event::Tick { elapsed, guests }) if self.saved => {
                // Nobody loses the page while using it.
                self.waited = if guests {
                    Duration::ZERO
                } else {
                    self.waited.saturating_add(elapsed)
                };
                if self.waited < RESCUE_AFTER {
                    return None;
                }
                // It keeps the time: one more failure opens the hotspot again.
                self.state = State::JoiningSaved;
                Some(Action::JoinSaved)
            }
            _ => None,
        }
    }

    fn open_hotspot(&mut self, problem: Problem) -> Action {
        self.problem = Some(problem);
        self.go(State::Hotspot, Action::OpenHotspot)
    }

    fn go(&mut self, state: State, action: Action) -> Action {
        self.state = state;
        self.waited = Duration::ZERO;
        action
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, Event, Problem, RESCUE_AFTER, Setup};
    use core::time::Duration;

    const FAILED: Event = Event::Failed(Problem::NotFound);

    fn tick(elapsed: Duration, guests: bool) -> Event {
        Event::Tick { elapsed, guests }
    }

    #[test]
    fn a_new_device_saves_a_network_only_when_it_works() {
        let (mut setup, action) = Setup::start(false);
        assert_eq!(action, Action::OpenHotspot);
        assert_eq!(setup.handle(Event::Chosen), Some(Action::JoinChosen));
        let wrong = Event::Failed(Problem::WrongPassword);
        assert_eq!(setup.handle(wrong), Some(Action::OpenHotspot));
        assert_eq!(setup.problem(), Some(Problem::WrongPassword));
        assert_eq!(setup.handle(Event::Chosen), Some(Action::JoinChosen));
        assert_eq!(setup.problem(), None);
        assert_eq!(setup.handle(Event::Joined), Some(Action::SaveChosen));
        assert!(setup.is_online());
    }

    #[test]
    fn a_new_device_keeps_its_hotspot() {
        let (mut setup, _) = Setup::start(false);
        assert_eq!(setup.handle(tick(RESCUE_AFTER, false)), None);
        assert_eq!(setup.handle(tick(RESCUE_AFTER, false)), None);
    }

    #[test]
    fn without_the_home_it_takes_turns_with_the_hotspot() {
        let (mut setup, action) = Setup::start(true);
        assert_eq!(action, Action::JoinSaved);
        assert_eq!(setup.handle(FAILED), Some(Action::JoinSaved));
        assert_eq!(setup.handle(tick(RESCUE_AFTER, false)), None);
        assert_eq!(setup.handle(FAILED), Some(Action::OpenHotspot));
        // Not while someone uses the page.
        assert_eq!(setup.handle(tick(RESCUE_AFTER, true)), None);
        assert_eq!(
            setup.handle(tick(RESCUE_AFTER, false)),
            Some(Action::JoinSaved)
        );
        assert_eq!(setup.handle(FAILED), Some(Action::OpenHotspot));
        assert_eq!(
            setup.handle(tick(RESCUE_AFTER, false)),
            Some(Action::JoinSaved)
        );
        assert_eq!(setup.handle(Event::Joined), None);
        assert!(setup.is_online());
    }

    #[test]
    fn a_rescue_tries_once_and_then_opens_the_hotspot() {
        let (mut setup, action) = Setup::rescue();
        assert_eq!(action, Action::JoinSaved);
        assert_eq!(setup.handle(FAILED), Some(Action::OpenHotspot));
        assert_eq!(setup.problem(), Some(Problem::NotFound));
    }

    #[test]
    fn a_short_cut_does_not_open_the_hotspot() {
        let (mut setup, _) = Setup::start(true);
        assert_eq!(setup.handle(tick(RESCUE_AFTER, false)), None);
        assert_eq!(setup.handle(Event::Joined), None);
        assert_eq!(setup.handle(FAILED), Some(Action::JoinSaved));
        assert!(!setup.is_online());
        // The time counts from this cut.
        assert_eq!(setup.handle(FAILED), Some(Action::JoinSaved));
    }

    #[test]
    fn the_button_works_always() {
        for saved in [false, true] {
            let (mut setup, _) = Setup::start(saved);
            assert_eq!(setup.handle(Event::ButtonHeld), Some(Action::Forget));
        }
    }

    #[test]
    fn late_events_do_nothing() {
        let (mut setup, _) = Setup::start(false);
        assert_eq!(setup.handle(Event::Joined), None);
        assert_eq!(setup.handle(FAILED), None);
        assert!(!setup.is_online());
    }
}
