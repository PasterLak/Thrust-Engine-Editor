use super::Tip;

pub const TIPS: &[Tip] = &[
    (
        "Synced.whose",
        "The host's: one for all. Each player's: everyone who joins gets one and steers it, such as the hero.",
        "У хозяина: один на всех. У каждого игрока: каждый вошедший получает свой и управляет им, например герой.",
        "Beim Gastgeber: eines für alle. Bei jedem Spieler: jeder bekommt ein eigenes und steuert es, etwa den Helden.",
    ),
    (
        "Synced.fields",
        "What else all players see, by commas: Health.left, Door.open. Place, speed, colour and moves go by themselves.",
        "Что ещё видят все игроки, через запятую: Health.left, Door.open. Место, скорость, цвет и движения передаются сами.",
        "Was alle Spieler noch sehen, mit Kommas: Health.left, Door.open. Ort, Tempo, Farbe und Bewegungen gehen von selbst.",
    ),
    (
        "Synced.taken",
        "Whoever pushes it moves it without delay until it rests: crates, balls. It needs a loose body.",
        "Кто толкает, тот и двигает без задержки, пока предмет не остановится: ящики, мячи. Нужно свободное тело.",
        "Wer es schiebt, bewegt es ohne Verzögerung, bis es ruht: Kisten, Bälle. Es braucht einen freien Körper.",
    ),
    (
        "Synced.apart",
        "How far beside the one before the next player starts.",
        "На сколько в стороне от предыдущего появляется следующий игрок.",
        "Wie weit neben dem vorigen der nächste Spieler beginnt.",
    ),
    (
        "Multiplayer.port",
        "The number under which the game is found on a computer, 1 to 65000. The same for all.",
        "Номер, под которым игру находят на компьютере, от 1 до 65000. У всех одинаковый.",
        "Die Nummer, unter der das Spiel auf einem Rechner zu finden ist, 1 bis 65000. Bei allen gleich.",
    ),
    (
        "Multiplayer.seats",
        "How many can play together, the host too. 2 to 64.",
        "Сколько человек играет вместе, считая хозяина. От 2 до 64.",
        "Wie viele zusammen spielen können, mit dem Gastgeber. 2 bis 64.",
    ),
    (
        "Multiplayer.messages",
        "Messages that all players hear, by commas: goal, round over. Others stay on one computer.",
        "Сообщения, которые слышат все игроки, через запятую: goal, round over. Остальные не покидают компьютер.",
        "Nachrichten, die alle Spieler hören, mit Kommas: goal, round over. Andere bleiben auf einem Rechner.",
    ),
    (
        "Multiplayer.values",
        "Values that are the same for all players, by commas: score, round.",
        "Значения, одинаковые у всех игроков, через запятую: score, round.",
        "Werte, die bei allen Spielern gleich sind, mit Kommas: score, round.",
    ),
];
