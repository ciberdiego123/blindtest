//! The game rules, through `RoomService`.

use blindtest::{
    error::GameError,
    host_auth::HostAuth,
    room::{BuzzResult, Player, Room, RoomView, RoundState},
    service::RoomService,
};

type Result<T> = std::result::Result<T, GameError>;

/// A room with a logged-in host.
struct Game {
    service: RoomService,
    host: String,
    code: String,
}

impl Game {
    async fn new() -> Self {
        let service = RoomService::new(HostAuth::new("secret".into()));
        let host = service.login("secret").await.unwrap();
        let code = service.create_room(Some(&host)).unwrap().code;
        Self {
            service,
            host,
            code,
        }
    }

    fn join(&self, name: &str) -> Player {
        self.service.join(&self.code, name).unwrap()
    }

    fn buzz(&self, player: &Player) -> Result<RoomView> {
        self.service.buzz(&self.code, &player.token)
    }

    fn host(&self, action: impl FnOnce(&mut Room) -> Result<()>) -> Result<RoomView> {
        self.service
            .host_action(&self.code, Some(&self.host), action)
    }

    fn view(&self) -> RoomView {
        self.service.view(&self.code).unwrap()
    }
}

fn names(view: &RoomView) -> Vec<&str> {
    view.players.iter().map(|p| p.name.as_str()).collect()
}

fn is_rule_violation<T>(result: Result<T>) -> bool {
    matches!(result, Err(GameError::RuleViolation(_)))
}

fn is_forbidden<T>(result: Result<T>) -> bool {
    matches!(result, Err(GameError::Forbidden(_)))
}

#[tokio::test]
async fn wrong_password_is_refused() {
    let game = Game::new().await;
    assert!(is_forbidden(game.service.login("nope").await));
}

#[tokio::test]
async fn only_the_host_of_a_room_can_run_it() {
    let game = Game::new().await;
    let other_host = game.service.login("secret").await.unwrap();
    for token in [Some(other_host.as_str()), Some("made-up"), None] {
        let result = game.service.host_action(&game.code, token, Room::next_song);
        assert!(is_forbidden(result));
    }
}

#[tokio::test]
async fn room_codes_are_four_letters_and_lookups_ignore_case() {
    let game = Game::new().await;
    assert_eq!(game.code.len(), 4);
    assert!(game.code.chars().all(|c| c.is_ascii_uppercase()));
    let typed = format!(" {} ", game.code.to_lowercase());
    game.service.join(&typed, "Alice").unwrap();
}

#[tokio::test]
async fn names_must_be_unique_in_a_room() {
    let game = Game::new().await;
    game.join("Élodie");
    assert!(is_rule_violation(game.service.join(&game.code, " élodie ")));
}

#[tokio::test]
async fn names_have_one_to_twenty_characters() {
    let game = Game::new().await;
    assert!(is_rule_violation(game.service.join(&game.code, "   ")));
    assert!(is_rule_violation(
        game.service.join(&game.code, &"é".repeat(21))
    ));
    game.join(&"é".repeat(20)); // 20 characters, but 40 bytes
}

#[tokio::test]
async fn a_room_holds_fifty_players() {
    let game = Game::new().await;
    for i in 0..50 {
        game.join(&format!("Player {i}"));
    }
    assert!(is_rule_violation(game.service.join(&game.code, "One more")));
}

#[tokio::test]
async fn cannot_buzz_before_the_song_starts() {
    let game = Game::new().await;
    let alice = game.join("Alice");
    assert!(is_rule_violation(game.buzz(&alice)));
}

#[tokio::test]
async fn first_buzz_locks_everyone_else_out() {
    let game = Game::new().await;
    let (alice, bob) = (game.join("Alice"), game.join("Bob"));
    game.host(Room::next_song).unwrap();

    assert_eq!(game.buzz(&alice).unwrap().state, RoundState::Locked);
    assert!(is_rule_violation(game.buzz(&bob)));
}

#[tokio::test]
async fn only_one_of_many_simultaneous_buzzes_wins() {
    let game = Game::new().await;
    let players: Vec<_> = (0..50).map(|i| game.join(&format!("P{i}"))).collect();
    for _ in 0..20 {
        game.host(Room::next_song).unwrap();
        let start = std::sync::Barrier::new(players.len());
        let winners = std::thread::scope(|scope| {
            let threads: Vec<_> = players
                .iter()
                .map(|player| {
                    scope.spawn(|| {
                        start.wait();
                        game.buzz(player).is_ok()
                    })
                })
                .collect();
            threads
                .into_iter()
                .map(|thread| thread.join().unwrap())
                .filter(|won| *won)
                .count()
        });
        assert_eq!(winners, 1);
        assert_eq!(game.view().buzzes.len(), 1);
    }
}

#[tokio::test]
async fn correct_answer_scores_a_point_and_ends_the_song() {
    let game = Game::new().await;
    let alice = game.join("Alice");
    game.host(Room::next_song).unwrap();
    game.buzz(&alice).unwrap();

    let view = game.host(Room::mark_correct).unwrap();
    assert_eq!(view.state, RoundState::Revealed);
    assert_eq!(view.players[0].score, 1);
    assert_eq!(view.buzzes[0].result, BuzzResult::Correct);
    assert!(is_rule_violation(game.host(Room::mark_correct)));
}

#[tokio::test]
async fn wrong_answer_reopens_buzzers_for_the_others_only() {
    let game = Game::new().await;
    let (alice, bob) = (game.join("Alice"), game.join("Bob"));
    game.host(Room::next_song).unwrap();
    game.buzz(&alice).unwrap();

    let view = game.host(Room::mark_wrong).unwrap();
    assert_eq!(view.state, RoundState::Open);
    assert!(is_rule_violation(game.buzz(&alice)));
    let view = game.buzz(&bob).unwrap();
    let buzzed: Vec<_> = view.buzzes.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(buzzed, ["Alice", "Bob"]);
}

#[tokio::test]
async fn song_ends_when_everyone_answered_wrong() {
    let game = Game::new().await;
    let alice = game.join("Alice");
    game.host(Room::next_song).unwrap();
    game.buzz(&alice).unwrap();
    let view = game.host(Room::mark_wrong).unwrap();
    assert_eq!(view.state, RoundState::Revealed);
}

#[tokio::test]
async fn skipping_ends_the_song_without_a_point() {
    let game = Game::new().await;
    let alice = game.join("Alice");
    assert!(is_rule_violation(game.host(Room::skip_song)));
    game.host(Room::next_song).unwrap();
    game.buzz(&alice).unwrap();

    let view = game.host(Room::skip_song).unwrap();
    assert_eq!(view.state, RoundState::Revealed);
    assert_eq!(view.buzzes[0].result, BuzzResult::Wrong);
    assert_eq!(view.players[0].score, 0);
}

#[tokio::test]
async fn next_song_clears_buzzes_and_lockouts() {
    let game = Game::new().await;
    let alice = game.join("Alice");
    game.join("Bob");
    game.host(Room::next_song).unwrap();
    game.buzz(&alice).unwrap();
    game.host(Room::mark_wrong).unwrap();

    let view = game.host(Room::next_song).unwrap();
    assert_eq!(view.song_number, 2);
    assert!(view.buzzes.is_empty());
    game.buzz(&alice).unwrap();
}

#[tokio::test]
async fn scoreboard_is_sorted_by_score_then_join_order() {
    let game = Game::new().await;
    game.join("Alice");
    let bob = game.join("Bob");
    game.join("Carol");
    let view = game.host(|room| room.adjust_score(&bob.id, 3)).unwrap();
    assert_eq!(names(&view), ["Bob", "Alice", "Carol"]);
}

#[tokio::test]
async fn removing_the_player_who_buzzed_reopens_the_buzzers() {
    let game = Game::new().await;
    let alice = game.join("Alice");
    game.join("Bob");
    game.host(Room::next_song).unwrap();
    game.buzz(&alice).unwrap();

    let view = game.host(|room| room.remove_player(&alice.id)).unwrap();
    assert_eq!(view.state, RoundState::Open);
    assert_eq!(names(&view), ["Bob"]);
    assert!(view.buzzes.is_empty());
}

#[tokio::test]
async fn every_change_is_pushed_and_versions_increase() {
    let game = Game::new().await;
    let mut updates = game.service.subscribe(&game.code).unwrap();
    assert_eq!(updates.borrow_and_update().version, 0);

    let alice = game.join("Alice");
    assert!(updates.has_changed().unwrap());
    assert_eq!(updates.borrow_and_update().version, 1);

    game.host(Room::next_song).unwrap();
    assert_eq!(updates.borrow_and_update().version, 2);

    game.buzz(&alice).unwrap();
    assert_eq!(updates.borrow_and_update().version, 3);

    // A refused action changes nothing
    assert!(is_rule_violation(game.buzz(&alice)));
    assert!(!updates.has_changed().unwrap());
}

#[tokio::test]
async fn views_never_contain_secrets() {
    let game = Game::new().await;
    let alice = game.join("Alice");
    let json = serde_json::to_string(&game.view()).unwrap();
    assert!(json.contains(&alice.id));
    assert!(!json.contains(&alice.token));
    assert!(!json.contains(&game.host));
}
