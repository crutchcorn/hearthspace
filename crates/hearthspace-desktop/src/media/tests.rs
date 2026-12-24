//! Exercise the service against an isolated session bus, never the user's players.
use super::*;
use crate::file_launch::test_support::{Bus, Fixture, assert_success, child_root};
use std::time::Instant;

struct TestPlayer(SyncSender<&'static str>);

#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl TestPlayer {
    #[zbus(property)]
    fn metadata(&self) -> std::collections::HashMap<&str, zbus::zvariant::Value<'_>> {
        [("xesam:title", zbus::zvariant::Value::from("Track\n One"))].into()
    }
    #[zbus(property)]
    fn playback_status(&self) -> &str {
        "Playing"
    }
    #[zbus(property)]
    fn can_pause(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_play(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        false
    }
    fn play_pause(&self) {
        self.0.try_send("pause").unwrap();
    }
    fn previous(&self) {
        self.0.try_send("previous").unwrap();
    }
}

fn wait_for(player: &mut Player, expected: [bool; 3]) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while player.poll() != expected {
        assert!(
            Instant::now() < deadline,
            "last capabilities {:?}",
            player.enabled
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn capabilities_follow_the_current_player_and_disable_on_exit() {
    if child_root().is_none() {
        let fixture = Fixture::new();
        let bus = Bus::start(fixture.path());
        let mut child = fixture
            .child("media::tests::capabilities_follow_the_current_player_and_disable_on_exit");
        assert_success(child.env("DBUS_SESSION_BUS_ADDRESS", &bus.address));
        return;
    }
    let (sender, receiver) = sync_channel(2);
    let server = Builder::session()
        .unwrap()
        .name("org.mpris.MediaPlayer2.Test")
        .unwrap()
        .serve_at("/org/mpris/MediaPlayer2", TestPlayer(sender))
        .unwrap()
        .build()
        .unwrap();
    let mut player = Player::default();
    wait_for(&mut player, [false, true, true]);
    assert!(player.playing);
    assert_eq!(player.title, "Track One");
    player.play(Transport::Previous);
    player.play(Transport::PlayPause);
    assert_eq!(
        receiver.recv_timeout(Duration::from_secs(3)).unwrap(),
        "pause"
    );
    drop(server);
    wait_for(&mut player, [false; 3]);
    assert!(!player.playing && player.title.is_empty());
}
