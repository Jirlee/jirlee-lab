//! Turns presses of the talk key into the start and end of a dictation.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// Whoever holds the key for longer than this wants to speak while holding it.
const TAP: Duration = Duration::from_millis(350);

/// The keys that can start a dictation: ones that write nothing by themselves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TalkKey {
    /// The Ctrl key on the right.
    #[default]
    RightCtrl,
    /// The key that opens a context menu.
    Menu,
    /// Pause.
    Pause,
    /// Scroll Lock.
    ScrollLock,
    /// F8.
    F8,
    /// F9.
    F9,
}

impl TalkKey {
    /// Every choice, the default first.
    pub const ALL: [TalkKey; 6] = [TalkKey::RightCtrl, TalkKey::Menu, TalkKey::Pause, TalkKey::ScrollLock, TalkKey::F8, TalkKey::F9];
}

/// How the talk key is used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TalkMode {
    /// Hold it while speaking, or tap it to start and again to finish.
    #[default]
    TapOrHold,
    /// Only while it is held.
    Hold,
    /// Tap to start, tap to finish.
    Tap,
}

/// What to do about a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Begin to listen.
    Start,
    /// Stop listening and write the text.
    Finish,
    /// Stop listening and forget it.
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    /// Nothing happens; the key is up.
    Idle,
    /// The key is down and somebody may be speaking.
    Held { since: Instant },
    /// The key is down for a tap that has not decided anything yet.
    Tapping { since: Instant, listening: bool },
    /// Listening while the key is up.
    HandsFree,
    /// The dictation is over, but the key is still down.
    LettingGo,
}

/// Follows the talk key through a dictation.
#[derive(Debug)]
pub struct Talk {
    mode: TalkMode,
    state: State,
}

impl Talk {
    /// Starts out silent.
    pub fn new(mode: TalkMode) -> Talk {
        Talk { mode, state: State::Idle }
    }

    /// Changes how the key is used, from its next press on.
    pub fn set_mode(&mut self, mode: TalkMode) {
        self.mode = mode;
    }

    /// The talk key went down. A key that repeats while it is held changes nothing.
    pub fn press(&mut self, now: Instant) -> Option<Action> {
        let (state, action) = match (self.state, self.mode) {
            (State::Idle, TalkMode::Tap) => (State::Tapping { since: now, listening: false }, None),
            (State::Idle, _) => (State::Held { since: now }, Some(Action::Start)),
            (State::HandsFree, TalkMode::Tap) => (State::Tapping { since: now, listening: true }, None),
            (State::HandsFree, _) => (State::LettingGo, Some(Action::Finish)),
            (state, _) => (state, None),
        };
        self.state = state;
        action
    }

    /// The talk key went up.
    pub fn release(&mut self, now: Instant) -> Option<Action> {
        let short = |since: Instant| now.saturating_duration_since(since) < TAP;
        let (state, action) = match (self.state, self.mode) {
            (State::Held { since }, TalkMode::TapOrHold) if short(since) => (State::HandsFree, None),
            // too short to have said anything
            (State::Held { since }, _) if short(since) => (State::Idle, Some(Action::Cancel)),
            (State::Held { .. }, _) => (State::Idle, Some(Action::Finish)),
            (State::Tapping { since, listening: false }, _) if short(since) => (State::HandsFree, Some(Action::Start)),
            (State::Tapping { since, listening: true }, _) if short(since) => (State::Idle, Some(Action::Finish)),
            (State::Tapping { listening: true, .. }, _) => (State::HandsFree, None),
            (State::HandsFree, _) => (State::HandsFree, None),
            _ => (State::Idle, None),
        };
        self.state = state;
        action
    }

    /// Another key went down. Together with a held talk key that is a shortcut such as Ctrl + C.
    pub fn other_key(&mut self) -> Option<Action> {
        let (state, action) = match self.state {
            State::Held { .. } => (State::LettingGo, Some(Action::Cancel)),
            State::Tapping { listening: false, .. } => (State::LettingGo, None),
            State::Tapping { listening: true, .. } => (State::HandsFree, None),
            state => (state, None),
        };
        self.state = state;
        action
    }

    /// A dictation began or ended some other way, such as with a button.
    pub fn set_listening(&mut self, listening: bool) {
        self.state = match (listening, self.state) {
            (true, _) => State::HandsFree,
            (false, State::Held { .. } | State::Tapping { .. } | State::LettingGo) => State::LettingGo,
            (false, _) => State::Idle,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::{Cancel, Finish, Start};

    /// Presses (`+`) and releases (`-`) the talk key, or presses another key (`c`), at these times in
    /// milliseconds.
    fn play(mode: TalkMode, keys: &[(char, u64)]) -> Vec<Option<Action>> {
        let (mut talk, start) = (Talk::new(mode), Instant::now());
        let act = |&(key, at): &(char, u64)| {
            let now = start + Duration::from_millis(at);
            match key {
                '+' => talk.press(now),
                '-' => talk.release(now),
                _ => talk.other_key(),
            }
        };
        keys.iter().map(act).collect()
    }

    #[test]
    fn holding_talks_until_the_key_is_let_go() {
        for mode in [TalkMode::TapOrHold, TalkMode::Hold] {
            assert_eq!(play(mode, &[('+', 0), ('+', 500), ('-', 2000)]), [Some(Start), None, Some(Finish)]);
        }
    }

    #[test]
    fn tapping_talks_until_the_next_tap() {
        assert_eq!(
            play(TalkMode::TapOrHold, &[('+', 0), ('-', 100), ('+', 3000), ('-', 3100), ('+', 4000)]),
            [Some(Start), None, Some(Finish), None, Some(Start)]
        );
        assert_eq!(play(TalkMode::Tap, &[('+', 0), ('-', 100), ('+', 3000), ('-', 3100)]), [None, Some(Start), None, Some(Finish)]);
        assert_eq!(play(TalkMode::Hold, &[('+', 0), ('-', 100)]), [Some(Start), Some(Cancel)]);
    }

    #[test]
    fn a_shortcut_is_not_a_dictation() {
        assert_eq!(play(TalkMode::TapOrHold, &[('+', 0), ('c', 200), ('-', 300), ('+', 900)]), [Some(Start), Some(Cancel), None, Some(Start)]);
        assert_eq!(play(TalkMode::Tap, &[('+', 0), ('c', 200), ('-', 300)]), [None, None, None]);
        assert_eq!(play(TalkMode::TapOrHold, &[('+', 0), ('-', 100), ('c', 500)]), [Some(Start), None, None], "typing goes on while hands-free");
    }

    #[test]
    fn a_dictation_that_a_button_ended_does_not_start_again_on_release() {
        let (mut talk, now) = (Talk::new(TalkMode::TapOrHold), Instant::now());
        assert_eq!(talk.press(now), Some(Start));
        talk.set_listening(false);
        assert_eq!(talk.release(now + TAP), None);
        talk.set_listening(true);
        assert_eq!(talk.press(now + TAP), Some(Finish));
    }
}
