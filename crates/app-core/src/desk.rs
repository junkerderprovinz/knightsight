//! The own desk's state as the page names it, from what the tisch crate reports.

use knightsight_tisch::session::{DisconnectReason, Event};
use knightsight_tisch::{Error, Status};

use crate::{DeskEvent, DeskTrouble};
use crate::snapshot::Desk;

impl From<Status> for Desk {
    fn from(status: Status) -> Self {
        match status {
            Status { enabled: false, .. } => Desk::Absent,
            Status { hosted: true, .. } => Desk::Open { shown: false },
            Status { .. } => Desk::Closed,
        }
    }
}

impl From<&Error> for DeskTrouble {
    fn from(error: &Error) -> Self {
        match error {
            Error::Declined => DeskTrouble::Declined,
            _ => DeskTrouble::Other,
        }
    }
}

impl DeskEvent {
    /// What the panel makes of an event of the host window. `None` while it still connects.
    pub fn of(event: &Event) -> Option<DeskEvent> {
        match event {
            Event::Connecting => None,
            Event::Connected => Some(DeskEvent::Connected),
            Event::Shown(shown) => Some(DeskEvent::Shown(*shown)),
            Event::Disconnected { reason: DisconnectReason::LoginFailed, .. } => Some(DeskEvent::SignInFailed),
            Event::Disconnected { reason: DisconnectReason::Fatal(_) | DisconnectReason::HostGone | DisconnectReason::Other { .. }, .. } => Some(DeskEvent::BrokeOff),
            Event::Disconnected { .. } => Some(DeskEvent::Ended),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_desk_is_absent_until_child_sessions_are_on() {
        assert_eq!(Desk::from(Status { enabled: false, session: Some(3), hosted: false }), Desk::Absent);
        assert_eq!(Desk::from(Status { enabled: true, session: None, hosted: false }), Desk::Closed);
        assert_eq!(Desk::from(Status { enabled: true, session: Some(3), hosted: false }), Desk::Closed);
        assert_eq!(Desk::from(Status { enabled: true, session: Some(3), hosted: true }), Desk::Open { shown: false });
    }

    #[test]
    fn a_desk_that_breaks_off_is_told_apart_from_one_that_was_ended() {
        let gone = |reason| DeskEvent::of(&Event::Disconnected { reason, detail: None });
        assert_eq!(gone(DisconnectReason::Other { code: 3335, extended: 0 }), Some(DeskEvent::BrokeOff));
        assert_eq!(gone(DisconnectReason::Fatal(7)), Some(DeskEvent::BrokeOff));
        assert_eq!(gone(DisconnectReason::HostGone), Some(DeskEvent::BrokeOff));
        assert_eq!(gone(DisconnectReason::EndedRemotely), Some(DeskEvent::Ended));
        assert_eq!(gone(DisconnectReason::Closed), Some(DeskEvent::Ended));
    }

    #[test]
    fn a_wrong_password_is_told_apart_from_a_desk_that_ended() {
        let gone = |reason| Event::Disconnected { reason, detail: None };
        assert_eq!(DeskEvent::of(&gone(DisconnectReason::LoginFailed)), Some(DeskEvent::SignInFailed));
        assert_eq!(DeskEvent::of(&gone(DisconnectReason::Cancelled)), Some(DeskEvent::Ended));
        assert_eq!(DeskEvent::of(&gone(DisconnectReason::SignedOut)), Some(DeskEvent::Ended));
        assert_eq!(DeskEvent::of(&Event::Connected), Some(DeskEvent::Connected));
        assert_eq!(DeskEvent::of(&Event::Connecting), None);
        assert_eq!(DeskEvent::of(&Event::Shown(true)), Some(DeskEvent::Shown(true)));
    }

    #[test]
    fn only_a_declined_prompt_counts_as_declined() {
        assert_eq!(DeskTrouble::from(&Error::Declined), DeskTrouble::Declined);
        assert_eq!(DeskTrouble::from(&Error::NoSession), DeskTrouble::Other);
        assert_eq!(DeskTrouble::from(&Error::Helper("exited with 5".into())), DeskTrouble::Other);
    }
}
