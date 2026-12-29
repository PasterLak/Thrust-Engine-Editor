use super::Language;
use std::collections::HashMap;
use std::sync::LazyLock;

type Row = (&'static str, &'static str, &'static str, &'static str);

const WORDS: &[Row] = &[
    ("visual.text", "Text", "Текст", "Text"),
    ("visual.picture", "Picture", "Схема", "Bild"),
    (
        "visual.text.tip",
        "The file as text",
        "Файл как текст",
        "Die Datei als Text",
    ),
    (
        "visual.picture.tip",
        "The same file as a tree or as cards. Changes go straight into the text.",
        "Тот же файл деревом или карточками. Правки сразу попадают в текст.",
        "Dieselbe Datei als Baum oder als Karten. Änderungen stehen sofort im Text.",
    ),
    (
        "visual.large",
        "This file is too large for a picture. Open it as text.",
        "Этот файл слишком велик для схемы. Откройте его как текст.",
        "Diese Datei ist zu groß für ein Bild. Öffne sie als Text.",
    ),
    (
        "visual.hint",
        "Write here, Enter keeps it",
        "Напишите здесь, Enter сохранит",
        "Hier schreiben, Enter behält es",
    ),
    (
        "visual.otherwise",
        "otherwise, one after the other",
        "иначе, по очереди",
        "sonst, eins nach dem anderen",
    ),
    (
        "visual.add.mind",
        "New mind",
        "Новое поведение",
        "Neues Verhalten",
    ),
    (
        "visual.add.branch",
        "Add a branch",
        "Добавить ветку",
        "Zweig hinzufügen",
    ),
    (
        "visual.add.want",
        "Add a wish",
        "Добавить желание",
        "Wunsch hinzufügen",
    ),
    (
        "visual.add.rule",
        "New fact or rule",
        "Новый факт или правило",
        "Neuer Fakt oder Regel",
    ),
    ("visual.new.deed", "do something", "сделать что-то", "etwas tun"),
    (
        "visual.new.when",
        "as soon as this is true, it interrupts",
        "как только верно, прерывает",
        "sobald es wahr ist, unterbricht es",
    ),
    (
        "visual.new.if",
        "only if this is true now",
        "только если сейчас верно",
        "nur wenn es jetzt wahr ist",
    ),
    (
        "visual.new.choose",
        "the strongest wish wins",
        "побеждает самое сильное желание",
        "der stärkste Wunsch gewinnt",
    ),
    (
        "visual.new.want",
        "a wish and how strong it is",
        "желание и его сила",
        "ein Wunsch und wie stark er ist",
    ),
    (
        "visual.new.repeat",
        "several times",
        "несколько раз",
        "mehrere Male",
    ),
    (
        "visual.new.wait",
        "some seconds",
        "несколько секунд",
        "einige Sekunden",
    ),
    (
        "visual.new.use",
        "the lines of another mind",
        "строки другого поведения",
        "die Zeilen eines anderen Verhaltens",
    ),
    (
        "visual.new.until",
        "stay at it until this is true",
        "не бросать, пока не станет верно",
        "dabei bleiben, bis es wahr ist",
    ),
    (
        "visual.new.elseif",
        "otherwise, if this is true",
        "иначе, если верно",
        "sonst, wenn es wahr ist",
    ),
    (
        "visual.new.else",
        "in every other case",
        "во всех других случаях",
        "in jedem anderen Fall",
    ),
    (
        "visual.new.mind",
        "a new mind",
        "новое поведение",
        "ein neues Verhalten",
    ),
    (
        "visual.new.rule",
        "a new rule",
        "новое правило",
        "eine neue Regel",
    ),
    (
        "visual.new.condition",
        "a new condition",
        "новое условие",
        "eine neue Bedingung",
    ),
    (
        "visual.inside",
        "Add inside",
        "Добавить внутрь",
        "Innen hinzufügen",
    ),
    (
        "visual.condition",
        "Add a condition",
        "Добавить условие",
        "Bedingung hinzufügen",
    ),
    (
        "visual.edit",
        "Change the text  Enter",
        "Изменить текст  Enter",
        "Text ändern  Enter",
    ),
    (
        "visual.up",
        "Move up  Alt+Up",
        "Выше  Alt+Вверх",
        "Nach oben  Alt+Hoch",
    ),
    (
        "visual.down",
        "Move down  Alt+Down",
        "Ниже  Alt+Вниз",
        "Nach unten  Alt+Runter",
    ),
    ("visual.delete", "Delete  Del", "Удалить  Del", "Löschen  Entf"),
    (
        "visual.drop",
        "Throw this text away",
        "Выбросить этот текст",
        "Diesen Text verwerfen",
    ),
    ("visual.again", "Go on writing", "Дописать", "Weiterschreiben"),
    (
        "visual.kept",
        "Not in the file yet",
        "Ещё не в файле",
        "Noch nicht in der Datei",
    ),
    (
        "visual.breaks",
        "This would break the lines around it. Look for a bracket or a quote too many.",
        "Это сломало бы соседние строки. Поищите лишнюю скобку или кавычку.",
        "Das würde die Zeilen daneben zerbrechen. Suche eine Klammer oder ein Anführungszeichen zu viel.",
    ),
    (
        "visual.note.inside",
        "There is a note inside. Change this place in the text.",
        "Внутри есть заметка. Измените это место в тексте.",
        "Darin steht eine Notiz. Ändere diese Stelle im Text.",
    ),
    (
        "visual.no.mind",
        "No file has this mind",
        "Ни в одном файле нет такого поведения",
        "Keine Datei hat dieses Verhalten",
    ),
    (
        "visual.scene",
        "no rule makes this, the scene or a script tells it",
        "это не выводит ни одно правило, это говорит сцена или скрипт",
        "keine Regel macht das, die Szene oder ein Skript sagt es",
    ),
    (
        "visual.wrong.unknown",
        "These words have no meaning here",
        "Эти слова здесь ничего не значат",
        "Diese Wörter bedeuten hier nichts",
    ),
    ("visual.wrong.brace", "{ is missing", "Не хватает {", "{ fehlt"),
    (
        "visual.wrong.open",
        "} is missing at the end",
        "В конце не хватает }",
        "} fehlt am Ende",
    ),
    (
        "visual.wrong.want",
        "Only want may stand in choose",
        "В choose может стоять только want",
        "In choose darf nur want stehen",
    ),
    (
        "visual.wrong.head",
        "A conclusion looks like this: can_open(Who, Door)",
        "Вывод выглядит так: can_open(Who, Door)",
        "Eine Folgerung sieht so aus: can_open(Who, Door)",
    ),
    (
        "visual.wrong.condition",
        "A condition looks like this: near(X, Y), not dead(X) or N >= 3",
        "Условие выглядит так: near(X, Y), not dead(X) или N >= 3",
        "Eine Bedingung sieht so aus: near(X, Y), not dead(X) oder N >= 3",
    ),
    (
        "visual.wrong.dot",
        "The dot at the end is missing",
        "В конце не хватает точки",
        "Der Punkt am Ende fehlt",
    ),
    (
        "visual.is.mind",
        "A mind. Its branches stand from top to bottom, the higher one is more important.",
        "Поведение. Ветки идут сверху вниз, верхняя важнее.",
        "Ein Verhalten. Die Zweige stehen von oben nach unten, der obere ist wichtiger.",
    ),
    (
        "visual.is.when",
        "Asked in every step. If it is true, it interrupts everything below.",
        "Проверяется на каждом шаге. Если верно, прерывает всё, что ниже.",
        "Wird in jedem Schritt gefragt. Ist es wahr, unterbricht es alles darunter.",
    ),
    (
        "visual.is.if",
        "Asked once, when its turn comes.",
        "Проверяется один раз, когда дойдёт очередь.",
        "Wird einmal gefragt, wenn es an der Reihe ist.",
    ),
    (
        "visual.is.repeat",
        "Does what stands inside several times.",
        "Повторяет то, что внутри, несколько раз.",
        "Tut mehrere Male, was darin steht.",
    ),
    (
        "visual.is.choose",
        "Takes the strongest wish and stays with it until it is done.",
        "Берёт самое сильное желание и доводит его до конца.",
        "Nimmt den stärksten Wunsch und bleibt dabei, bis er erledigt ist.",
    ),
    (
        "visual.is.want",
        "A wish. The larger the number, the stronger it is.",
        "Желание. Чем больше число, тем оно сильнее.",
        "Ein Wunsch. Je größer die Zahl, desto stärker.",
    ),
    (
        "visual.is.wait",
        "Waits so many seconds.",
        "Ждёт столько секунд.",
        "Wartet so viele Sekunden.",
    ),
    (
        "visual.is.use",
        "The lines of another mind stand here. A double click opens it.",
        "Здесь стоят строки другого поведения. Двойной щелчок откроет его.",
        "Hier stehen die Zeilen eines anderen Verhaltens. Ein Doppelklick öffnet es.",
    ),
    (
        "visual.is.deed",
        "A deed. The next one begins when it is done.",
        "Дело. Следующее начнётся, когда оно закончено.",
        "Eine Tat. Die nächste beginnt, wenn sie getan ist.",
    ),
    (
        "visual.is.rule",
        "This is true when everything below is true.",
        "Это верно, когда верно всё, что ниже.",
        "Das ist wahr, wenn alles darunter wahr ist.",
    ),
    (
        "visual.is.holds",
        "This must be true. A click on the name shows where it comes from.",
        "Это должно быть верно. Щелчок по имени покажет, откуда оно берётся.",
        "Das muss wahr sein. Ein Klick auf den Namen zeigt, woher es kommt.",
    ),
    (
        "visual.is.fails",
        "This must not be true.",
        "Это не должно быть верно.",
        "Das darf nicht wahr sein.",
    ),
    (
        "visual.is.compares",
        "These two are compared.",
        "Эти двое сравниваются.",
        "Diese beiden werden verglichen.",
    ),
];

static KNOWN: LazyLock<HashMap<&str, [&'static str; 3]>> = LazyLock::new(|| {
    let row = |(key, english, russian, german): &Row| (*key, [*english, *russian, *german]);
    WORDS.iter().map(row).collect()
});

pub fn find(language: Language, key: &str) -> Option<&'static str> {
    KNOWN.get(key).map(|row| row[language as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_of_the_pictures_of_files_is_known() {
        assert_eq!(KNOWN.len(), WORDS.len());
        let sources = [
            include_str!("../desk/visual.rs"),
            include_str!("../desk/visual/cards.rs"),
            include_str!("../desk/visual/clauses.rs"),
            include_str!("../desk/visual/edits.rs"),
            include_str!("../desk/visual/field.rs"),
            include_str!("../desk/visual/hands.rs"),
            include_str!("../desk/visual/plans.rs"),
            include_str!("../desk/visual/show.rs"),
            include_str!("../desk/visual/strip.rs"),
            include_str!("../desk/visual/tree.rs"),
        ];
        let used: std::collections::HashSet<_> = sources
            .iter()
            .flat_map(|source| source.split("\"visual.").skip(1))
            .map(|piece| format!("visual.{}", piece.split('"').next().unwrap()))
            .collect();
        let known: std::collections::HashSet<_> = WORDS.iter().map(|own| own.0.to_owned()).collect();
        let missing: Vec<_> = used.symmetric_difference(&known).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }
}
