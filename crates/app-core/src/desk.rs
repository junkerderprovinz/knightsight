//! The own desk's state as the page names it, from what the tisch crate reports.

use knightsight_tisch::{Error, Status};

use crate::DeskTrouble;
use crate::snapshot::Desk;

impl From<Status> for Desk {
    fn from(status: Status) -> Self {
        match status {
            Status { enabled: false, .. } => Desk::Absent,
            Status { hosted: true, .. } => Desk::Open,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_desk_is_absent_until_child_sessions_are_on() {
        assert_eq!(Desk::from(Status { enabled: false, session: Some(3), hosted: false }), Desk::Absent);
        assert_eq!(Desk::from(Status { enabled: true, session: None, hosted: false }), Desk::Closed);
        assert_eq!(Desk::from(Status { enabled: true, session: Some(3), hosted: false }), Desk::Closed);
        assert_eq!(Desk::from(Status { enabled: true, session: Some(3), hosted: true }), Desk::Open);
    }

    #[test]
    fn only_a_declined_prompt_counts_as_declined() {
        assert_eq!(DeskTrouble::from(&Error::Declined), DeskTrouble::Declined);
        assert_eq!(DeskTrouble::from(&Error::NoSession), DeskTrouble::Other);
        assert_eq!(DeskTrouble::from(&Error::Helper("exited with 5".into())), DeskTrouble::Other);
    }
}
