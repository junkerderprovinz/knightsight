use super::*;

fn disconnected(code: i32, extended: i32) -> Signal {
    Signal::Disconnected { code, extended, detail: None }
}

fn reason(event: Option<Event>) -> DisconnectReason {
    match event {
        Some(Event::Disconnected { reason, .. }) => reason,
        other => panic!("expected a disconnect, got {other:?}"),
    }
}

fn connected() -> Machine {
    let mut machine = Machine::default();
    machine.handle(Signal::Open);
    machine.handle(Signal::Credentials);
    machine.handle(Signal::LoginComplete);
    machine
}

#[test]
fn a_connection_goes_from_prompt_to_connected() {
    let mut machine = Machine::default();
    assert_eq!(machine.handle(Signal::Open), None);
    assert_eq!(machine.phase(), Phase::Prompting);
    assert_eq!(machine.handle(Signal::Credentials), Some(Event::Connecting));
    assert_eq!(machine.handle(Signal::LoginComplete), Some(Event::Connected));
    assert_eq!(machine.phase(), Phase::Connected);
}

#[test]
fn dismissing_the_prompt_ends_before_anything_connects() {
    let mut machine = Machine::default();
    machine.handle(Signal::Open);
    assert_eq!(reason(machine.handle(Signal::PromptCancelled)), DisconnectReason::Cancelled);
    assert_eq!(machine.phase(), Phase::Idle);
}

#[test]
fn closing_during_the_prompt_ends_at_once() {
    let mut machine = Machine::default();
    machine.handle(Signal::Open);
    assert_eq!(reason(machine.handle(Signal::Close)), DisconnectReason::Closed);
    assert_eq!(machine.handle(Signal::Credentials), None);
    assert_eq!(machine.phase(), Phase::Idle);
}

#[test]
fn closing_waits_for_the_control_to_disconnect() {
    let mut machine = connected();
    assert_eq!(machine.handle(Signal::Close), None);
    assert_eq!(machine.phase(), Phase::Closing);
    assert_eq!(reason(machine.handle(disconnected(3, 0))), DisconnectReason::Closed);
    assert_eq!(machine.phase(), Phase::Idle);
}

#[test]
fn a_disconnect_while_closing_counts_as_closed_whatever_its_code() {
    let mut machine = connected();
    machine.handle(Signal::Close);
    let event = machine.handle(Signal::Disconnected { code: 2055, extended: 0, detail: Some("why".into()) });
    assert_eq!(event, Some(Event::Disconnected { reason: DisconnectReason::Closed, detail: Some("why".into()) }));
}

#[test]
fn signing_out_inside_the_session_is_reported_as_such() {
    let mut machine = connected();
    assert_eq!(reason(machine.handle(disconnected(3, 12))), DisconnectReason::SignedOut);
}

#[test]
fn a_wrong_password_is_a_failed_login() {
    let mut machine = Machine::default();
    machine.handle(Signal::Open);
    machine.handle(Signal::Credentials);
    assert_eq!(reason(machine.handle(disconnected(2055, 0))), DisconnectReason::LoginFailed);
}

#[test]
fn the_disconnect_detail_reaches_the_caller() {
    let mut machine = connected();
    let event = machine.handle(Signal::Disconnected { code: 2308, extended: 0, detail: Some("Socket closed.".into()) });
    assert_eq!(
        event,
        Some(Event::Disconnected {
            reason: DisconnectReason::Other { code: 2308, extended: 0 },
            detail: Some("Socket closed.".into()),
        })
    );
}

#[test]
fn a_fatal_error_ends_the_connection() {
    let mut machine = connected();
    assert_eq!(reason(machine.handle(Signal::FatalError(4))), DisconnectReason::Fatal(4));
    assert_eq!(machine.phase(), Phase::Idle);
}

#[test]
fn losing_the_window_unasked_is_told_apart_from_closing() {
    let mut machine = connected();
    assert_eq!(reason(machine.handle(Signal::HostGone)), DisconnectReason::HostGone);

    let mut machine = connected();
    machine.handle(Signal::Close);
    assert_eq!(reason(machine.handle(Signal::HostGone)), DisconnectReason::Closed);
}

#[test]
fn late_and_repeated_signals_are_ignored() {
    let mut machine = connected();
    assert_eq!(machine.handle(Signal::LoginComplete), None);
    assert_eq!(machine.handle(Signal::Open), None);
    machine.handle(disconnected(3, 0));
    assert_eq!(machine.handle(disconnected(3, 0)), None);
    assert_eq!(machine.handle(Signal::HostGone), None);
    assert_eq!(machine.handle(Signal::Close), None);
    assert_eq!(machine.phase(), Phase::Idle);
}

#[test]
fn an_idle_machine_can_open_again() {
    let mut machine = connected();
    machine.handle(disconnected(3, 0));
    machine.handle(Signal::Open);
    assert_eq!(machine.phase(), Phase::Prompting);
}

#[test]
fn disconnect_codes_map_to_reasons() {
    let cases = [
        ((1, 0), DisconnectReason::Closed),
        ((2, 0), DisconnectReason::EndedRemotely),
        ((3, 0), DisconnectReason::EndedRemotely),
        ((3, 11), DisconnectReason::EndedRemotely),
        ((3, 2), DisconnectReason::SignedOut),
        ((2055, 0), DisconnectReason::LoginFailed),
        ((264, 0), DisconnectReason::Other { code: 264, extended: 0 }),
    ];
    for ((code, extended), expected) in cases {
        assert_eq!(DisconnectReason::from_codes(code, extended), expected, "code {code} extended {extended}");
    }
}
